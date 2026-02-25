# futu-rs Roadmap

## Phase 1：协议基础 & 项目骨架

**目标**：完成项目初始化，实现与 OpenD 的最基本通信能力，并以查询持仓作为端到端验证。

- [x] 初始化 Cargo workspace，配置依赖（tokio、prost、bytes、sha1 等）
- [x] 引入富途官方 Protobuf 定义文件，编写 `build.rs` 完成 proto 编译
- [x] 实现协议头（44 字节）编解码（小端序、SHA1 校验）
- [x] 实现 TCP 连接管理，完成 `InitConnect`（协议 ID 1001）握手
- [x] 实现 `KeepAlive`（协议 ID 1004）心跳定时发送
- [x] 定义统一错误类型（`FutuError`）
- [x] 获取交易账户列表（GetAccList）
- [x] 解锁交易（UnlockTrade）
- [x] 查询持仓（GetPositionList）—— 作为协议层端到端验证
- [x] 编写集成测试：连接 OpenD → InitConnect → GetAccList → GetPositionList 全链路跑通

**交付物**：能够与本地 OpenD 建立连接、保持心跳，并成功查询到持仓数据。

---

## Phase 2：交易接口

**目标**：在 Phase 1 基础上补全完整的交易操作能力。

- [ ] 查询账户资金（GetFunds）
- [ ] 下单（PlaceOrder）
- [ ] 改单（ModifyOrder）
- [ ] 撤单（ModifyOrder - 撤单类型）
- [ ] 查询当日订单（GetOrderList）
- [ ] 查询当日成交（GetDealList）
- [ ] 查询历史订单/成交（GetHistoryOrderList / GetHistoryDealList）
- [ ] 订单状态推送（UpdateOrder / UpdateDeal）

**交付物**：支持模拟盘与真实盘的完整下单-改单-撤单-查询流程。

---

## Phase 3：行情接口

**目标**：实现核心行情数据获取能力。

- [ ] 获取全局状态（GetGlobalState，协议 ID 1002）
- [ ] 股票基本信息查询（GetSecurityStaticInfo）
- [ ] 实时报价快照（GetSecuritySnapshot）
- [ ] 订阅/退订注册（Sub）
- [ ] 实时报价推送（UpdateBasicQot）
- [ ] K 线数据拉取（GetKL / RequestHistoryKL）
- [ ] 逐笔成交（GetTicker）
- [ ] 买卖盘（GetOrderBook）
- [ ] 经纪队列（GetBrokerQueue）
- [ ] 股票筛选（StockFilter）
- [ ] 板块列表与板块内股票（GetPlateList / GetPlateSecurity）
- [ ] 推送回调机制：注册 handler，异步分发推送消息

**交付物**：完整的行情数据获取与实时推送订阅能力。

---

## Phase 4：加密通信

**目标**：支持 OpenD 加密模式，保证通信安全。

- [ ] 实现 RSA 1024 PKCS1 分段加解密（用于 InitConnect）
- [ ] 实现 AES-ECB 加解密（用于后续通信），包含自定义 padding 逻辑
- [ ] 根据 InitConnect 返回的 `connAESKey` 自动切换加密通道
- [ ] 加密/非加密模式兼容，通过配置切换
- [ ] 编写加解密单元测试与加密模式集成测试

**交付物**：支持在加密模式下与 OpenD 正常通信。

---

## Phase 5：客户端架构优化

**目标**：提升 SDK 的易用性、健壮性和性能。

- [ ] 请求-响应自动匹配（基于 SerialNo 的 Future 调度）
- [ ] 连接断线自动重连与状态恢复
- [ ] 请求超时控制与重试策略
- [ ] 连接池支持（多 OpenD 实例负载分配）
- [ ] 流量控制：遵守富途接口限频规则
- [ ] 浮点精度处理：内部统一使用 `Decimal` 类型
- [ ] 全面的日志输出（tracing）

**交付物**：生产可用级别的稳定客户端。

---

## Phase 6：开发者体验

**目标**：降低使用门槛，提供完善的文档与示例。

- [ ] 编写 examples：行情订阅、K 线拉取、下单交易、加密连接
- [ ] 完善 API 文档（`cargo doc`）
- [ ] 提供 `FutuClientBuilder` 构建器模式，简化配置
- [ ] 类型安全的市场/股票代码封装（`Market::HK`、`Security::new("HK", "00700")`）
- [ ] 发布到 crates.io

**交付物**：开发者友好的公开 SDK。

---

## Phase 7：高级功能（远期）

**目标**：扩展高级场景支持。

- [ ] 期权链查询与期权交易
- [ ] 期货行情与交易
- [ ] 多市场统一抽象（港股、美股、A 股）
- [ ] WebSocket 网关支持（如果富途后续开放）
- [ ] 策略回测框架集成接口
- [ ] CLI 工具：命令行快速查行情/下单
