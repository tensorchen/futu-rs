use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use bytes::BytesMut;
use prost::Message;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use tokio::sync::Mutex;
use tokio::task::JoinHandle;
use tracing::{debug, info, warn};

use crate::codec::{
    self, PROTO_ID_INIT_CONNECT, PROTO_ID_KEEP_ALIVE, PROTO_ID_TRD_GET_ACC_LIST,
    PROTO_ID_TRD_GET_POSITION_LIST, PROTO_ID_TRD_UNLOCK_TRADE,
};
use crate::error::{FutuError, Result};
use crate::pb::{init_connect, keep_alive, trd_common, trd_get_acc_list, trd_get_position_list, trd_unlock_trade};

pub struct FutuClient {
    stream: Arc<Mutex<TcpStream>>,
    serial_no: AtomicU32,
    conn_id: Option<u64>,
    keep_alive_handle: Option<JoinHandle<()>>,
}

impl FutuClient {
    pub async fn connect(addr: &str) -> Result<Self> {
        let stream = TcpStream::connect(addr).await?;
        info!("Connected to OpenD at {}", addr);
        Ok(FutuClient {
            stream: Arc::new(Mutex::new(stream)),
            serial_no: AtomicU32::new(1),
            conn_id: None,
            keep_alive_handle: None,
        })
    }

    fn next_serial_no(&self) -> u32 {
        self.serial_no.fetch_add(1, Ordering::SeqCst)
    }

    async fn send_and_recv<Req: Message, Resp: Message + Default>(
        &self,
        proto_id: u32,
        request: &Req,
    ) -> Result<(codec::ProtoHeader, Resp)> {
        let serial_no = self.next_serial_no();
        let packet = codec::build_packet(proto_id, serial_no, request);

        let mut stream = self.stream.lock().await;

        stream.write_all(&packet).await?;
        stream.flush().await?;
        debug!("Sent proto_id={} serial_no={}", proto_id, serial_no);

        // Read response header
        let mut header_buf = vec![0u8; codec::HEADER_SIZE];
        stream.read_exact(&mut header_buf).await?;

        let mut hbuf = BytesMut::from(&header_buf[..]);
        let header = codec::ProtoHeader::decode(&mut hbuf)?;

        if header.proto_id != proto_id {
            return Err(FutuError::UnexpectedProtoId {
                expected: proto_id,
                got: header.proto_id,
            });
        }

        // Read body
        let mut body_buf = vec![0u8; header.body_len as usize];
        stream.read_exact(&mut body_buf).await?;

        // Verify SHA1
        let computed = codec::sha1_hash(&body_buf);
        if computed != header.body_sha1 {
            return Err(FutuError::Sha1Mismatch);
        }

        let resp = Resp::decode(&body_buf[..])?;
        debug!("Received proto_id={} serial_no={}", header.proto_id, header.serial_no);

        Ok((header, resp))
    }

    pub async fn init_connect(
        &mut self,
        client_id: &str,
        client_ver: i32,
    ) -> Result<init_connect::S2c> {
        let request = init_connect::Request {
            c2s: init_connect::C2s {
                client_ver,
                client_id: client_id.to_string(),
                recv_notify: Some(true),
                packet_enc_algo: Some(-1), // PacketEncAlgo_None
                push_proto_fmt: Some(0),   // Protobuf
                programming_language: Some("Rust".to_string()),
            },
        };

        let (_, resp): (_, init_connect::Response) =
            self.send_and_recv(PROTO_ID_INIT_CONNECT, &request).await?;

        check_ret_type(resp.ret_type, &resp.ret_msg, resp.err_code)?;

        let s2c = resp.s2c.ok_or(FutuError::MissingResponseData)?;
        self.conn_id = Some(s2c.conn_id);

        info!(
            "InitConnect success: server_ver={}, conn_id={}, keep_alive_interval={}s",
            s2c.server_ver, s2c.conn_id, s2c.keep_alive_interval
        );

        // Start keep-alive task
        self.start_keep_alive(s2c.keep_alive_interval as u64);

        Ok(s2c)
    }

    fn start_keep_alive(&mut self, interval_secs: u64) {
        if let Some(h) = self.keep_alive_handle.take() {
            h.abort();
        }

        let stream = self.stream.clone();
        let serial_no = Arc::new(AtomicU32::new(1_000_000)); // separate range for keep-alive

        let handle = tokio::spawn(async move {
            let mut interval = tokio::time::interval(tokio::time::Duration::from_secs(interval_secs));
            loop {
                interval.tick().await;

                let now = SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .unwrap()
                    .as_secs() as i64;

                let request = keep_alive::Request {
                    c2s: keep_alive::C2s { time: now },
                };

                let sn = serial_no.fetch_add(1, Ordering::SeqCst);
                let packet = codec::build_packet(PROTO_ID_KEEP_ALIVE, sn, &request);

                let mut s = stream.lock().await;
                if let Err(e) = s.write_all(&packet).await {
                    warn!("KeepAlive send failed: {}", e);
                    break;
                }
                if let Err(e) = s.flush().await {
                    warn!("KeepAlive flush failed: {}", e);
                    break;
                }

                // Read keep-alive response
                let mut header_buf = vec![0u8; codec::HEADER_SIZE];
                if let Err(e) = s.read_exact(&mut header_buf).await {
                    warn!("KeepAlive read header failed: {}", e);
                    break;
                }
                let mut hbuf = BytesMut::from(&header_buf[..]);
                match codec::ProtoHeader::decode(&mut hbuf) {
                    Ok(header) => {
                        let mut body_buf = vec![0u8; header.body_len as usize];
                        if let Err(e) = s.read_exact(&mut body_buf).await {
                            warn!("KeepAlive read body failed: {}", e);
                            break;
                        }
                        debug!("KeepAlive ok, serial_no={}", header.serial_no);
                    }
                    Err(e) => {
                        warn!("KeepAlive decode header failed: {}", e);
                        break;
                    }
                }
            }
        });

        self.keep_alive_handle = Some(handle);
    }

    pub async fn get_acc_list(&self) -> Result<Vec<trd_common::TrdAcc>> {
        let request = trd_get_acc_list::Request {
            c2s: trd_get_acc_list::C2s {
                user_id: 0,
                trd_category: None,
                need_general_sec_account: None,
            },
        };

        let (_, resp): (_, trd_get_acc_list::Response) =
            self.send_and_recv(PROTO_ID_TRD_GET_ACC_LIST, &request).await?;

        check_ret_type(resp.ret_type, &resp.ret_msg, resp.err_code)?;

        let s2c = resp.s2c.ok_or(FutuError::MissingResponseData)?;
        info!("GetAccList: {} accounts found", s2c.acc_list.len());
        Ok(s2c.acc_list)
    }

    pub async fn unlock_trade(&self, pwd_md5: &str) -> Result<()> {
        let request = trd_unlock_trade::Request {
            c2s: trd_unlock_trade::C2s {
                unlock: true,
                pwd_md5: Some(pwd_md5.to_string()),
                security_firm: None,
            },
        };

        let (_, resp): (_, trd_unlock_trade::Response) =
            self.send_and_recv(PROTO_ID_TRD_UNLOCK_TRADE, &request).await?;

        check_ret_type(resp.ret_type, &resp.ret_msg, resp.err_code)?;

        info!("UnlockTrade success");
        Ok(())
    }

    pub async fn get_position_list(
        &self,
        trd_env: i32,
        acc_id: u64,
        trd_market: i32,
    ) -> Result<Vec<trd_common::Position>> {
        let request = trd_get_position_list::Request {
            c2s: trd_get_position_list::C2s {
                header: trd_common::TrdHeader {
                    trd_env,
                    acc_id,
                    trd_market,
                },
                filter_conditions: None,
                filter_pl_ratio_min: None,
                filter_pl_ratio_max: None,
                refresh_cache: None,
            },
        };

        let (_, resp): (_, trd_get_position_list::Response) =
            self.send_and_recv(PROTO_ID_TRD_GET_POSITION_LIST, &request)
                .await?;

        check_ret_type(resp.ret_type, &resp.ret_msg, resp.err_code)?;

        let s2c = resp.s2c.ok_or(FutuError::MissingResponseData)?;
        info!("GetPositionList: {} positions found", s2c.position_list.len());
        Ok(s2c.position_list)
    }
}

impl Drop for FutuClient {
    fn drop(&mut self) {
        if let Some(h) = self.keep_alive_handle.take() {
            h.abort();
        }
    }
}

fn check_ret_type(ret_type: i32, ret_msg: &Option<String>, err_code: Option<i32>) -> Result<()> {
    if ret_type != 0 {
        return Err(FutuError::ServerError {
            ret_type,
            ret_msg: ret_msg.clone().unwrap_or_default(),
            err_code,
        });
    }
    Ok(())
}
