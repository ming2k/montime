# <img src="data/icons/hicolor/scalable/apps/com.hihusky.montime.svg" width="40" alt=""> Montime · 山时

[English](README.md) · 简体中文

基于 [Optics](https://github.com/ming2k/optics) 的 Linux 桌面番茄钟。点击「开始」后自动在专注和休息之间切换。窗口被遮挡时仍会计时，退出应用后停止计时。

![山时主界面、统计页和设置页](docs/preview.png)

## 界面语言

山时支持英文和简体中文。启动时依次读取 `MONTIME_LANG`、`LC_ALL`、`LC_MESSAGES` 和 `LANG`，采用第一个非空值。`zh`、`zh_CN.UTF-8`、`zh-Hans` 等中文区域设置使用简体中文，其他语言或未设置时使用英文。

如需单独指定界面、窗口标题和通知的语言，请先退出已有实例，再选择一条命令运行。

```sh
MONTIME_LANG=en montime
MONTIME_LANG=zh montime
```

## 桌面集成

- 窗口标题显示剩余时间、阶段和暂停状态，切换窗口时也能看到倒计时。
- 阶段自然结束时发送桌面通知。静音只关闭铃声。手动跳过、暂停和试听不会发送通知。
- 同一 D-Bus 会话内只运行一个实例。再次启动时会把启动器提供的 Wayland 激活令牌转交给已有窗口。是否切换焦点由合成器决定。
- 缺少会话总线时，计时器仍可独立运行，单实例和桌面通知不可用。显示通知需要桌面环境提供通知服务。

## 节奏与提示

默认专注 25 分钟，短休 5 分钟，每完成 4 次专注长休 15 分钟。固定间隔能省去反复决定何时休息的步骤。[Biwer 等人的研究](https://doi.org/10.1111/bjep.12593)比较了 24/6、12/3 和自主休息，不能据此确定所有人的最佳时长。可以按任务和个人感受调整。

- 橙点表示当前专注，绿点表示本轮已完成的专注。跳过不计入完成次数。左侧重置键只重置计时和本轮进度，保留历史。
- 计时期间没有滴答声。休息结束时用上行双音提示回到任务，短休开始时用下行双音提示放下手头工作，长休开始时用低音长尾提示可以离开桌面。固定的声音对应关系便于不看屏幕也能判断阶段。
- 右上角扬声器控制自动提示。开启时立即试听当前阶段，关闭时停止播放。开启提示后，点击「开始」会响铃，暂停时响一声低沉的木质敲击音，继续时音调升高。两声各约 0.4 秒，静音时均不播放。设置页可单独试听，静音时仍可主动试听。
- 右上角调节键打开设置。分钟支持小数，时长舍入到秒。保存后保留正在运行或已暂停的倒计时。按 Esc 取消。设置保存在 `$XDG_CONFIG_HOME/montime/settings`，默认位于 `~/.config/montime/settings`。

## 专注记录

默认窗口为 360 × 510 逻辑像素，可以放大。点击首页底部的「累计专注」查看今日、近 7 天（含今天）和累计的专注次数与时长。打开统计页时计时继续运行。

每次自然结束的专注会保存完成时间和本次专注的秒数。暂停、休息和未完成的专注不计入时长。跨午夜的专注按本地完成日期归类。退出后保留历史，未完成的倒计时不会恢复。

按 [XDG 基础目录规范](https://specifications.freedesktop.org/basedir/latest/) 将个人历史存入 `$XDG_DATA_HOME/montime/focus.sqlite3`，默认位置为 `~/.local/share/montime/focus.sqlite3`。配置和历史分开保存。若 XDG 变量为空或使用相对路径，则使用默认位置。

从 v0.0.1 升级时，山时会在首次启动时分别导入旧版 `pomodoro` 目录中的设置和专注记录。已有的 `montime` 文件优先，旧文件会保留。

## 构建与运行

运行需要 Linux Wayland 和 Vulkan 1.3 驱动。中文界面还需要中文字体。构建需要 Rust 1.85+、Git、pkg-config、Meson 1.8+、Ninja、支持 C23 `#embed` 的编译器、libclang、slangc 和 spirv-val，以及以下开发文件。

- Wayland、wayland-protocols、libxkbcommon、Vulkan、libsystemd
- Fontconfig、FreeType、HarfBuzz、FriBidi
- ALSA、SQLite 3.38+、D-Bus

```sh
cargo build --locked --release
./target/release/montime
```

Cargo 按锁文件获取 Optics 0.0.124，默认将其静态链接到程序。无需另外克隆 Optics。SQLite 和其他系统库由发行版提供。

## 发行版打包

桌面资源位于 [data](data)，应用 ID 为 `com.hihusky.montime`。下表以 `/usr` 为安装前缀。

| 上游文件 | 安装位置 |
| --- | --- |
| `target/release/montime` | `/usr/bin/montime` |
| `data/com.hihusky.montime.desktop` | `/usr/share/applications/` |
| `data/com.hihusky.montime.metainfo.xml` | `/usr/share/metainfo/` |
| `data/icons/hicolor/` | `/usr/share/icons/hicolor/`，保留尺寸和 `apps` 子目录 |
| `LICENSE`、`THIRD_PARTY_NOTICES` | `/usr/share/licenses/montime/` |

图标提供可缩放 SVG 和 16、24、32、48、64、128、256、512 像素的 PNG。AppStream 默认截图对应 [docs/preview.png](docs/preview.png)。桌面文件、图标、AppStream、Wayland 和 D-Bus 使用同一个应用 ID。发行版自行管理安装、升级和卸载。

```sh
desktop-file-validate data/*.desktop
appstreamcli validate --strict --no-net data/*.metainfo.xml
```

## 测试

运行 `cargo test --locked` 检查计时、设置、历史记录、音频波形和界面交互。使用独立的会话总线运行以下测试，以模拟通知服务并验证重复启动。

```sh
dbus-run-session -- cargo test --locked desktop_session -- --ignored
```

运行 `cargo test audio_output -- --ignored` 会通过默认 ALSA 设备播放声音。

### 中文字体与测试环境

应用通过 Optics 使用 Fontconfig 发现宿主字体。运行 `fc-list :lang=zh-cn` 可以检查当前环境能否找到中文字体。运行 `cargo test chinese_glyphs_render_distinctly -- --ignored` 可比较实际渲染的中文字形。

历史记录测试直接使用临时数据库。不要为了隔离数据库把整个进程的 `XDG_DATA_HOME` 指向空目录，这也会改变 Fontconfig 查找用户字体的位置。

## 本地联调工作树

在联调工作树 `montime-local` 中配置本地 SDK 路径。Cargo 自动读取
`.cargo/config.toml`，也可以用 `--config .cargo/local.toml` 显式加载。
Git 忽略这两个文件。提交前用 `git diff --cached` 确认本地路径产生的
锁文件变化不会进入 `main`。
