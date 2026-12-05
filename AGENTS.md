# Ensign

开始工作前与交付或关闭 Issue 前，请阅读规范的 [PerishLab delivery governance](https://github.com/PerishLab/.github/blob/main/GOVERNANCE.md)。该文档拥有全组织范围的 Issue、Pull Request 与验收政策；本文件仅保留仓库级约束，不重复抄录组织政策。

## Question

`ensign` 是基于 `keel` 构建的纯 `keel` 调用方（caller）与身份认证产品（authentik 形态的 IdP），并在 `codehull` 上轨前先行验证完整交付体系（version train、acts、release lane、ship）。它需要回答的核心问题是：如何在不自建授权账本、不依赖外部厂商冷启动、不在稳态路径引入环境 `sudo` 的前提下，把凭证持有证明稳定映射为 `keel` `Operator`，并向人类用户与非交互服务/代理安全交付身份认证与密钥托管能力。

## Responsibility

- **身份域闭环**：负责注册（enrollment）、凭据、会话、恢复、API keys、OIDC、forward-auth、签名及其 API/Web/CLI 仪式。
- **引擎与调用方边界**：`keel` 引擎规律位于 `keel` 的 `AGENTS.md` 与源码中，本仓从外部遵循之；需要引擎新能力时走 `keel` gate 原语与上游 Issue/发布，不在本地拼装账本。
- **仓内组件分工**：
  - `crates/api`（package `api`，二进制 `ensign-api`）：服务端与 `keel` 调用方。
  - `crates/lib`（公开 package `ensign-client`）：纯客户端协议与本地登录托管，提供 `Client::open`、`Client::login`、`Client::identity` 与 `Client::exchange`。
  - `crates/cli`（package 与二进制 `ensign`）：产品锚点 CLI，管理 `ENSIGN_` 级联配置与既有 schema-1 数据目录，通过 HTTP grant 资源执行 `crown`，向 `ensign-client` 显式传参并拥有命令级观测与引导文案。
  - `apps/web`（`@perishlab/ensign-web`）：基于 Design 的独立 Svelte 浏览器表面；`src/views/*.svelte` 经 Design Vite 扫描生成 `virtual:perish/views`，`src/main.ts` 挂载 Design 的 `Views`（不自建路由器），共享组件位于 `src/lib/components`；构建产出 `dist/` 与独立静态服务器 `dist/.perish/server.mjs`。
  - `charts/ensign`：Helm 交付声明（chart version `0.0.0`，由 `wharf` 注入发布标记），以 ConfigMap 提供 `ensign.toml` 与 `<release>-web-client`，协调双 OCI 服务、`bootstrap` Job 与持久化 PostgreSQL。
  - `Containerfile` 与 `deploy`：`Containerfile` 仅接收自身与旁侧 `ensign-api` 二进制构建无配置镜像；`deploy` 为唯一 Compose 入口（含 `ensign.toml`），项目名为 `ensign-<lane>`（取自 `PERISH_LANE`，默认 `main`）。

## Invariants

### 架构与依赖边界

- **依赖方向**：`ensign` -> `keel-gate` -> `keel`，辅以 `radicula-config`（配置机制）、`radicula-oidc`（共享 JWT/PKCE/exchange 协议）及 `plumb`（仅用应用前缀/获取与发布身份，绝不引入其词汇）；绝不作为 `keel` 的 workspace sibling，分发沿 `keel` 通道进行。
- **语法与词汇法则**：Ectropy 拥有语法法则（单词、block/path <= 4、无注释），Plumb 拥有仓库布局与规范 `ectropy.toml`；词汇表由可执行源码表达并受 Ectropy 检查。
- **稳态 `Operator` 与 `.sudo()` 例外**：`Operator` 是唯一的稳态 `keel` 接缝；`ensign` 证明持有并提供 `Operator`，资源形状、grants、生命周期、事务、存储与事件仍属 `keel`。仪式可组合 `keel` 原语，但绝不重述 grant 构造或在稳态效果中使用环境 `sudo`；首个管理员就是普通 `Actor` 加普通 `@grant`。`clippy.toml` 禁用 `keel::Core::sudo`，仅 `crates/api/src/door/mod.rs` 中的身份诞生位点与逐测显式放行的状态篡改测试例外。`keel` 提供类型化 Rust grant 创建/撤销接口及统一 HTTP grant 资源。
- **配置与端口级联**：服务端运行环境变量沿 `API_` 前缀级联（`API_STORE_KIND` / `API_STORE_URL` / `API_STORE_PATH` / `API_ISS`）；端口覆盖使用 `KEEL_LISTEN_PORT`（由 `sidecar.toml` 的 `SIDECAR_PORT` 转换，产品代码永不直接读取）。本地开发由 `sidecar start|status|stop` 管理 API/Web 拓扑，CLI 通过 `ENSIGN_URL` 接收含 `/api` 的显式 API 根地址。
- **交互与协议面**：人类面仅开放 OIDC（code + PKCE）与 forward-auth；服务与代理的唯一非交互面是持 `ensign` bearer 换取已注册 `resource` 受众访问令牌的 RFC 8693 token exchange。Passkeys / email OTP / SMS OTP / 风控属 DEFERRED-ABSORB，永不作为基础底线或冷启动依赖。

### 冷启动与保管边界

- **无厂商冷启动**：冷启动以 **password primitive + recovery codes + sudo window** 为逃生梯，每层最后出口仅依赖下层持有，不依赖外部厂商。
- **Ceremony 与 Custody 分离**：`bootstrap` 是一次性启动仪式（有始有终，非行、非角色、非路由、非长驻模式）。保管席与运行席严格分离：能签发或持有 `sudo` 的进程不得服务请求；`serve` 仅校验前置条件并按名拒绝任何 `sudo` artifact；缺失前置条件为具名拒绝且绝不开启监听，重复或冲突状态视为 drift 而非静默重写。
- **Artifact 与 Actor 约束**：artifact 为具名秘密与唯一调用方指定目标——`sudo`（`keel` estate 创世）、`signing`（OIDC 密钥）、`key:<slug>`（消费者 `Actor` `<slug>` 的 bearer）。服务 `Actor` 为唯一活跃 `Actor` `ensign`（`kind=svc`、`barred=false`），持有普通 `keel` `@grant` 行；消费者 `Actor` 同样为 `kind=svc`，在同名 `resource` `App` `<slug>` 旁通过身份诞生创建，仅持自身行级 grant 而无 `ensign` 权限（`<slug>` 若撞名 `ensign` 或非自身已有 `Actor` 则为 drift）。`sudo` 仅属创世持有，永不转为账号或稳态角色；`sudo` 与 OIDC 签名可共享编排语法，但绝不共享保管、挂载、访问权限、生命周期或域归属。
- **秘密一次性生成**：每个秘密仅生成一次凭据并复用（`helm lint` 与 `helm template` 对二次 `randAlphaNum` 调用均须静默）；所有保留 artifact 携带 `helm.sh/resource-policy: keep`，删除须人工显式执行。

### 客户端、Web 与 Helm 边界

- **`ensign-client` 边界**：`Client::open` 复用显式数据主目录下的 schema-1 `state/pat.json`，`Client::login` 接收显式 home、endpoint、login 与 password；不读取任何环境变量，无 `plumb`、`locus`、服务端或 `keel` 依赖，不发观测事件，不建模供应商资源。请求拒绝重定向并设有限超时；登录在替换前先写私有新文件并拒绝占用中的 pending 文件；登出仅在确认服务端撤销后忘却主目录；`Client::exchange` 含密结果仅暴露给预期对等方。Discovery 仅作观测而非签发方信任断言，调用方自行核验 issuer、subject、audience、可信密钥与下游权限，token 响应本身不证明任何云角色或权限。
- **Web 拓扑与浏览器语义**：正式交付为双 OCI 拓扑（`ghcr.io/perishlab/ensign` 与 `ghcr.io/perishlab/ensign-web`，经 `deploy/web.Dockerfile` 打包），`charts/ensign` 默认 `web.enabled: true`，Ingress 将 `/api` 路由至 `ensign-api`、`/` 路由至 `ensign-web`（`/login`、`/logout`、`/settings`、`/callback`），须使用独立 issuer host 以防抢占其他应用路径；旧版内嵌浏览器页面（`legacy.html`、`client.mjs`、`style.css` 与 API `site` 模块）已退役，若关闭 `web.enabled`，API 仅服务 `/api`。Web 保留原生用户名/密码自动填充、安全本地回跳、密码清理、有界请求、重试与显式会话撤销清 cookie 语义（区别于 CLI bearer 登出）。`/client.json`（由 `<release>-web-client` ConfigMap 挂载至 `/web/dist/client.json`，附 `checksum/client` 注解与 `Cache-Control: no-store`，单页加载共享 cached-promise loader）仅含公开配置 `issuer`、`client` 及可选 `folio` URL 与同源 `observe` 路径（默认 `{}`，无效 `folio`/`observe` 降级为缺失，不可读时提示重试，不含密钥/令牌/密码/偏好）；`/settings` 通过 Folio（`/folio/v1/me/documents/preferences`，Ingress 去前缀转发 `/folio`）同步主题色调并仅驻留内存（登出或 401 时清零，绝不存 `localStorage`，设备配色仅作请求上下文）；浏览器仅将待处理 S256 PKCE 事务存 session storage，单次消费并在换码前清除回调参数，仅于内存保留 access token（需为客户端与 `folio` resource 受众精确注册 `/callback`），重载沿既有会话重走 PKCE。
- **Helm 安装与升级边界**：`charts/ensign` 消费 1 个 API 实例、1 个 Web 实例（启用时）及持久化 PostgreSQL，须显式设置稳定 `issuer`（私密镜像库须在顶层设置 `imagePullSecrets` 覆盖 API/bootstrap/web/PostgreSQL）。`bootstrap` 为按 revision 命名的独立普通 Job（可创建 custody Secrets 并读取保留的 `sudo` 与 `signing` artifact，6 次重试 / 10 分钟期限；serving 身份仅可读其具名 `signing` Secret，绝不可读 `sudo` 或写 Secrets）；`bootstrap` 将 `sudo` 与 `signing` 保持在 Helm 管辖集外，数据库凭据与 PVC 作为匹配恢复集保留，卸载或重建应用不构成替换身份的理由。API 固定单副本 `Recreate` 策略（允许更新期短暂中断，但不等同于节点故障围栏）；若从 Helm 4 server-side apply 的旧默认 `RollingUpdate` 升级，须使用 `--server-side=false --wait --wait-for-jobs --timeout 15m` 清理遗留字段，严禁强行替换或删除存储/保管库以强通升级；前序 Helm 操作未完成或未检查前不得发起新操作，Job 证据保留至多 1 天，回滚旧 chart 同步恢复其权限与更新策略。
- **Lane、Compose 与发布纪律**：lane 资源均带 `perish.owner=ensign` 与 `perish.lane=<lane>`（无珍贵状态、不发布宿主机端口，内部以短名 `pg`、`api` 应答）；跨产品在外部网络与外部卷 `perish-<lane>`（标签 `perish.owner=perish`、`perish.lane=<lane>`，全产品无归属，由使用方在 `--profile stack up` 前创建并在无产品使用时移除）交汇，仅 `api` 以 `api.ensign.internal` 接入网络（`issuer` 为 `http://api.ensign.internal:8080/api`，数据库绝不接入），产品仅在卷内 `<ns>/` 下写入（如 `bootstrap` 写入 `ensign/codehull.key` 供消费者只读挂载）。宿主机配置、全局工具链、凭据、Integration 检出与其他 lane 均在界外，遇阻即停报而非从 lane 内代修。严禁直接在 `main` 提交，分支经 guard 证明后以 `plumb land` 落盘并立即退役席位。发布经 `plumb` 与 `wharf` 执行，`plumb.toml` 声明 `ensign` 全目标安装与 `ensign-api` 仅 Linux 不安装；双二进制均调用 `plumb::identity!("ENSIGN")` 并以 `--version` 输出 `<binary> <marker>`，未绑定 `ensign-api` 除 `--version` 外拒绝一切操作；每个稳定版须补齐 changelog 并向 Depot 托付 skill。

## Non-goals

- 永久裁撤 SAML、LDAP、RADIUS、SCIM、流程引擎（flow engine）、表达式策略（expression policies）与上游联邦（upstream federation）。
- 不支持 OAuth `client_credentials` 或 `password` grant；RFC 8693 token exchange 不签发 identity token、refresh grant 或 session，不接受密码，且拒绝非已注册 `resource` 受众。
- 不在 `ensign` 中建模供应商 provider 对象、云角色表、信任策略或云账号行，不新增 `Actor` kind 或局部 `keel`/`gate` 语义，不设本地授权账本或 bootstrap 表，不在 `ensign-api` 中恢复内嵌浏览器页面；`ensign-client` 不引入 `plumb`、`locus`、`keel` 或隐式环境配置。
- 不在产品 lane 内修补宿主机、全局工具链、其他 lane 或绕开 `plumb` / `wharf` 手工发布。

## Authorities

- [DESIGN.md](DESIGN.md)：当前身份资源、掩蔽凭据（veiled credentials）、浏览器面、持有物、引导体系与公开客户端边界的唯一产品设计权威。
- [plumb.toml](plumb.toml)：仓库布局白名单、发布目标与产物（binary/cargo/oci/chart/skill）、Ectropy 例外授权及 `sidecar` 本地拓扑的权威声明。
- [clippy.toml](clippy.toml)：`keel::Core::sudo` 编译期禁用边界的机械约束。
- [PerishLab delivery governance](https://github.com/PerishLab/.github/blob/main/GOVERNANCE.md)：组织级 Issue、PR 与发布交付治理。
- `keel` 仓库 `AGENTS.md` 与源码：底层资源、grant、生命周期、事务与存储引擎规律的权威。

### Gaps

- 遇到 `keel` 引擎能力缺口时，向 `keel` 提交 Issue 并通过 registry 发布解决，严禁在 `ensign` 本地制作替代账本或变通；若发现架构冲突，立即暂停当前线程并上报仲裁。

## Verification

- **静态与仓库门禁**：
  - `plumb guard .`：查看并复现 pre-commit 钩子对精确暂存树执行的证明。
  - `plumb doctor .`：校验骨架、白名单、布局与词汇表；修改 `AGENTS.md` 或 `plumb.toml` 后须执行 `plumb affirm` 更新 `.plumb/affirmed.toml`。
  - `helm lint` 与 `helm template`：变更触及 `charts/ensign` 或 Helm 交付时手工执行，核验 Chart 合规且无重复 `randAlphaNum`。
  - 仓库已移除 `.runseal/` 目录及其包装脚本和自管 Git 钩子，一律以 Rust 原生测试与 `plumb` 工具为准。
- **服务端与 CLI 集成测试（Acts）**：
  - `crates/api/tests/acceptance`：在 `rig/bench.rs` 密封 estate 上通过 `api::router` 进程内验证身份底线、grants、OIDC、forward-auth 与 token exchange。
  - `crates/api/tests/bootstrap.rs`（ceremony、replay 表与 `serve` 拒绝 `sudo` artifact 等运行时拒绝）、`smoke.rs`（服务健康与 discovery 冒烟）、`swap.rs`（bootstrap 重跑保留 `Stage`）与 `crates/cli/tests/acceptance`（驱动 `ensign` CLI 对接 `ensign-api`）。设置 `ENSIGN_STORE_URL`（或 `API_STORE_URL`）指向具备 `CREATEDB` 权限的 Postgres 13+ 维护库即可按用例创建临时库。
  - Compose 运行器：`docker compose -f deploy/compose.yml --profile tools run --rm runner cargo test --locked -p api --test acceptance`（使用 `ensign_acts` 角色与 lane cargo 卷；若 lane 建于 `runner` 角色之前须重建）。栈联调：先执行 `cargo build --release --locked --bin ensign-api` 并复制 `target/release/ensign-api` 至仓库根，再以 `--profile stack up --build` 拉起（需先建好带标签外部 `perish-<lane>` 网络与卷；本 lane 可随时 `ps`/`logs`/`exec`/`down -v` 重建）。
- **Web 验证**：
  - 在 `apps/web` 通过 `pnpm test` 运行 Node 原生测试器覆盖 `tests/protocol.test.mjs`（依赖 Node 24 实验性 Web Storage 实现）；构建验证执行 `pnpm --filter @perishlab/ensign-web build`；本地开发与构建产物联调通过 `sidecar start|status|stop`（`web` 与 `web-built` 使用动态分配端口，开发态经 Design 代理接收显式 `API_URL`）。真实认证、持久化、故障与浏览器证据归属 Issue Artifacts。

## Exit

- 改动位于非 `main` 分支，预提交 `plumb guard` 通过并附带 `Plumb-Guard-Proof` trailer（严禁 `--no-verify`），且 `plumb doctor .` 对 `document.charter-skeleton`、`document.unstructured-whitelist`、`document.bailiwick-indexed`、`structure.seat-affirmed` 与 `unknown to the skeleton` 均零告警。
- 变更对应的 Rust acts、bootstrap/smoke/swap、CLI 验收、Web `pnpm test`/构建及 Helm lint/template 均已在最终修改后实测通过；若涉及部署运行态，须确认 `serve` 无法访问 `sudo` 且健康检查、discovery、签名密钥与数据库身份延续。
- 通过 `plumb land` 合并分支并立即退役工作席位；禁止跳过验证、越界修改宿主机或其他 lane，或未经实证宣称新身份已生效。
