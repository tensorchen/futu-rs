use anyhow::Result;
use tracing_subscriber::EnvFilter;

use futu_rs::client::FutuClient;

#[tokio::main]
async fn main() -> Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(EnvFilter::from_default_env().add_directive("futu_rs=debug".parse()?))
        .init();

    // 连接 OpenD（默认端口 11111）
    let addr = std::env::var("FUTU_OPEND_ADDR").unwrap_or_else(|_| "127.0.0.1:11111".to_string());
    let mut client = FutuClient::connect(&addr).await?;

    // 初始化连接
    let init_resp = client.init_connect("futu-rs-example", 100).await?;
    println!("Server version: {}", init_resp.server_ver);
    println!("Connection ID:  {}", init_resp.conn_id);
    println!("User ID:        {}", init_resp.login_user_id);

    // 获取交易账户列表
    let accounts = client.get_acc_list().await?;
    println!("\n=== Trade Accounts ({}) ===", accounts.len());
    for acc in &accounts {
        println!(
            "  AccID: {}, Env: {}, Markets: {:?}",
            acc.acc_id, acc.trd_env, acc.trd_market_auth_list
        );
    }

    // 如果有模拟账户，查询持仓
    if let Some(acc) = accounts.iter().find(|a| a.trd_env == 0) {
        // TrdEnv_Simulate = 0
        let market = acc.trd_market_auth_list.first().copied().unwrap_or(1);
        let positions = client.get_position_list(0, acc.acc_id, market).await?;

        println!(
            "\n=== Positions (AccID={}, Market={}) ===",
            acc.acc_id, market
        );
        if positions.is_empty() {
            println!("  (no positions)");
        }
        for pos in &positions {
            println!(
                "  {} {} | qty={} canSell={} | price={:.3} cost={:.3} | P/L={:.3} ({:.2}%)",
                pos.code,
                pos.name,
                pos.qty,
                pos.can_sell_qty,
                pos.price,
                pos.cost_price.unwrap_or(0.0),
                pos.pl_val,
                pos.pl_ratio.unwrap_or(0.0),
            );
        }
    } else {
        println!("\nNo simulate account found, skipping position query.");
    }

    // 等待一下让 keep-alive 跑一次
    tokio::time::sleep(tokio::time::Duration::from_secs(2)).await;
    println!("\nDone.");

    Ok(())
}
