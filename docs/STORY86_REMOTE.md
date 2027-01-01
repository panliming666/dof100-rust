# Rust 86 级独立试用服

适用于独立的 Linux x86_64 测试环境。包含一个普通频道、独立 MySQL 数据卷和一个加密入口。使用全新账号体系，和已有角色库分开。私有试用包包含程序、主线索引和阶段资源。请保持 index 目录中 6 个 JSON 文件同批更新。源码仓库只保存构建与部署文件，私有资源需自行准备。

## 选择客户端版本

首次安装前选定配置，两种配置共用同一套服务端程序。仅在独立测试客户端目录内将对应文件作为 `Script.pvf` 使用。

- 基础版使用下方命令，沿用分阶段 v1 客户端，关闭安徒恩。
- 单阶段觉醒及安徒恩版在下方 `python3 prepare.py` 命令末尾加 `--anton`，使用 `Script.anton86-radio-I.pvf`，SHA256 为 `E3E50D5E769FC4363C5317002B6CA9535B139543A12A0A186EF7B14114C9FA04`。准备工具同时写入服务端开关和客户端摘要。已初始化的试用服需要先停服备份，再成套更新 .env 中的 RUST86_ANTON、RUST86_PVF 和 remote100.json 中的 pvfSha256。
- I 版一觉和二觉分别在 50 级和 75 级各交 100 个无色小晶块，免觉醒试炼。持有对应的新手完成券也可以直接用券，保留无色。请配套使用 `index/story86-cubes.json`。
- 阶段为 86，启动时会拒绝其他阶段配置。85 级且完成任务 3779 后可接 12829，交付 100 个无色小晶块。86 级前往舰队区域 19/1 找海岚（NPC 330），每个魔刹石 1000 金币，50 个兑换一张门票。单人开战才扣票。同一服务进程内的断线恢复窗口为 300 秒。

## 首次安装

准备 Docker Engine、Compose v2、Python 3.10+ 和 OpenSSL。先检查机器的 CPU、内存和磁盘余量。数据库限制 0.65 核和 640 MiB，游戏进程限制 1.25 核和 1 GiB，二者合计最多 1.90 核和 1664 MiB。旧服所在主机若没有这些余量，请使用独立主机。准备专用空目录，目录本身权限 0700。以下命令在解包后的版本目录执行，使用有管理权限的 Linux 用户及常规 Docker UID 映射。

```sh
sha256sum -c SHA256SUMS
# 本机演练的示例。远程试用时 host 填客户端访问的域名或 IPv4，
# bind 填独立网卡的本机 IPv4，port 填事先确认未分配的新端口。
python3 prepare.py --host localhost --bind 127.0.0.1 --port 38443
docker compose config --quiet
docker compose up -d --wait db
docker compose run --rm --no-deps game --initialize-empty
docker compose up -d game
docker compose logs --tail 20 game
```

每次准备都会在 .env 中生成带随机后缀的独立项目名。启动前用 docker compose config 核对项目名和专用卷，避免使用全局 COMPOSE_PROJECT_NAME 或命令行参数覆盖它。升级时保留同一份 .env 和项目名。准备工具会拒绝已占用的本地监听地址、重复生成密钥和覆盖配置。初始化命令仅在新库运行一次，非空库会被拒绝。默认关闭注册。测试人员准备注册时将 .env 的 RUST86_REGISTRATION 设为 1，重新执行上面的 up -d game，注册完后设回 0 并再次执行。更新游戏容器会断开本试用服的在线连接。

仅对测试人员放行选定的一个 TCP 端口。MySQL 在这两个容器共用的独立网络内只监听回环地址。宿主机不发布数据库、原生游戏或中继端口。登录器保留 20 个本地路由编号，其中只开放 7001、10019 和 20181。证书按主机名和指纹校验，准备工具生成的自签证书有效期 365 天，到期前须换证并更新客户端指纹。不要分享 private 目录或数据库备份。

## 客户端与回退

- 使用独立的 100 精灵测试客户端目录和支持 RemoteProtocol v1 的登录器。基础版测试目录的 Script.pvf 使用 Script.stages-86-90-three-challenges-v1.pvf 对应内容，SHA256 为 D174AEB07627D7F8A012E4E32D57169586E4624A754C87E033E899B7B9CB164C。
- 将本次生成的 remote100.json 只放到测试客户端目录，并核对登录器的地址、端口、证书和 PVF 指纹与文件一致。正式客户端和旧服配置保持原样。测试时避免其他客户端占用本地转发端口。
- 停止试用执行 `docker compose down`，保留数据卷。重启用 `docker compose up -d`。升级前停服、备份专用数据卷、private、.env 与客户端连接配置。回退使用同一批次的程序、索引及备份，禁止把旧服库挂给此项目。

## 验证范围

测试脚本 tools/story86_remote_trial.py 需要全新空的 rust86_trial_ 前缀库、仅有该库权限的用户和本机数据库端口。先设置 DNF100_DB_ADDRESS、DNF100_DB_USER、DNF100_DB_PASSWORD、DNF100_DATABASE、DNF100_STORY86_DIR、DNF100_PVF_SHA256，在解包目录执行 `python3 tools/story86_remote_trial.py --host ./dof100-remote-host`。脚本会生成临时证书，在本机回环端口验证注册、登录、频道、建角、选角、注销、重启与重选。它会保留一次性库中的账号与角色，测试无需游戏账号。

剧情主线以男枪手单人路线为基准，独立多人测试覆盖普通副本 3 的两名角色。另测九张深渊图、63 条二觉任务链及安徒恩单人流程。多人剧情、多人攻坚、全职业连续升级和图形客户端操作需分别验收。此包以 86 级封顶，不开启 90 级突破，也不接入原有 100 服数据库。
