pub mod pb {
    pub mod common {
        include!("pb/common.rs");
    }
    pub mod init_connect {
        include!("pb/init_connect.rs");
    }
    pub mod keep_alive {
        include!("pb/keep_alive.rs");
    }
    pub mod get_global_state {
        include!("pb/get_global_state.rs");
    }
    pub mod qot_common {
        include!("pb/qot_common.rs");
    }
    pub mod trd_common {
        include!("pb/trd_common.rs");
    }
    pub mod trd_get_acc_list {
        include!("pb/trd_get_acc_list.rs");
    }
    pub mod trd_unlock_trade {
        include!("pb/trd_unlock_trade.rs");
    }
    pub mod trd_get_position_list {
        include!("pb/trd_get_position_list.rs");
    }
}

pub mod codec;
pub mod error;
pub mod client;
