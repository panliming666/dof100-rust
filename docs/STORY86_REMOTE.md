# Rust 86 级独立试用服

适用于独立的 Linux x86_64 测试环境。包含一个普通频道、独立 MySQL 数据卷和一个加密入口。使用全新账号体系，和已有角色库分开。私有试用包包含程序和已校验的主线索引。源码仓库只保存构建与部署文件，私有资源需自行准备。

## 首次安装

准备 Docker Engine、Compose v2、Python 3.10+ 和 OpenSSL。先检查机器的 CPU、内存和磁盘余量。数据库限制 0.65 核和 640 MiB，游戏进程限制 1.25 核和 1 GiB，二者合计最多 1.90 核和 1664 MiB。旧服所在主机若没有这些余量，请使用独立主机。准备专用空目录，目录本身权限 0700。以下命令在解包后的版本目录执行，使用有管理权限的 Linux 用户及常规 Docker UID 映射。

```sh
sha256sum -c SHA256SUMS
# 本机演练的示例。远程试用时 host 填客户端访问的域名或 IPv4，
# bind 填独立网卡的本机 IPv4，port 填事先确认未分配的新端口。
python3 prepare.py --host localhost --bind 127.0.0.1 --port 38443
docker compose -p rust86-preview config --quiet
docker compose -p rust86-preview up -d --wait db
docker compose -p rust86-preview run --rm --no-deps game --initialize-empty
docker compose -p rust86-preview up -d game
docker compose -p rust86-preview logs --tail 20 game
```

首次运行前确认 Docker 项目名 rust86-preview 及其卷均未使用。准备工具会拒绝已占用的本地监听地址、重复生成密钥和覆盖配置。初始化命令仅在新库运行一次，非空库会被拒绝。默认关闭注册。测试人员准备注册时将 .env 的 RUST86_REGISTRATION 设为 1，重新执行上面的 up -d game，注册完后设回 0 并再次执行。更新游戏容器会断开本试用服的在线连接。

仅对测试人员放行选定的一个 TCP 端口。MySQL 在这两个容器共用的独立网络内只监听回环地址。宿主机不发布数据库、原生游戏或中继端口。登录器保留 20 个本地路由编号，其中只开放 7001、10019 和 20181。证书按主机名和指纹校验，准备工具生成的自签证书有效期 365 天，到期前须换证并更新客户端指纹。不要分享 private 目录或数据库备份。

## 客户端与回退

- 使用独立的 100 精灵测试客户端目录和支持 RemoteProtocol v1 的登录器。测试目录的 Script.pvf 使用 Script.stages-86-90-three-challenges-v1.pvf 对应内容，SHA256 为 D174AEB07627D7F8A012E4E32D57169586E4624A754C87E033E899B7B9CB164C。
- 将本次生成的 remote100.json 只放到测试客户端目录，并核对登录器的地址、端口、证书和 PVF 指纹与文件一致。正式客户端和旧服配置保持原样。测试时避免其他客户端占用本地转发端口。
- 停止试用执行 `docker compose -p rust86-preview down`，保留数据卷。重启用 `docker compose -p rust86-preview up -d`。升级前停服、备份专用数据卷、private、.env 与客户端连接配置。回退使用同一批次的程序、索引及备份，禁止把旧服库挂给此项目。

## 验证范围

测试脚本 tools/story86_remote_trial.py 需要全新空的 rust86_trial_ 前缀库、仅有该库权限的用户和本机数据库端口。先设置 DNF100_DB_ADDRESS、DNF100_DB_USER、DNF100_DB_PASSWORD、DNF100_DATABASE、DNF100_STORY86_DIR、DNF100_PVF_SHA256，在解包目录执行 `python3 tools/story86_remote_trial.py --host ./dof100-remote-host`。脚本会生成临时证书，在本机回环端口验证注册、登录、频道、建角、选角、注销、重启与重选。它会保留一次性库中的账号与角色，测试无需游戏账号。

剧情主线以男枪手单人路线为基准，独立多人测试覆盖普通副本 3 的两名角色。多人剧情、团本、全部职业和图形客户端操作需分别验收。此包以 86 级封顶，不开启 90 级突破，也不接入原有 100 服数据库。
