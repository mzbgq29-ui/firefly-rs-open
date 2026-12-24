# firefly-rs · 流萤

纯 Rust · 零游戏引擎 · 实时 PMX 角色驱动与 NPR 渲染。设计参考 [Robin in C (Universal)](https://github.com/maracchi-konoenmuda/12-11-2026-Robin-in-C)。核心、渲染调度和原生宿主全部使用 Rust。没有 SDL2、CMake、自带 C/C++ 模块或 Python 运行时。GLSL 用 `include_str!` 内嵌。系统窗口服务、图形驱动和系统运行库仍然必需。

**本仓库只发布程序和源码，不提供角色模型或贴图。** 这是一个非官方渲染学习项目，代码和 GLSL 采用 [Apache-2.0](LICENSE)。模型和贴图的使用条件由各自权利人规定。请勿将模型、贴图、含资源的网页包或参考图上传到仓库、Issue 或 PR。

## 从公开构建开始

[GitHub Actions](https://github.com/mzbgq29-ui/firefly-rs-open/actions/workflows/ci.yml) 使用标准托管 runner 构建 Linux x86_64、Windows x86_64、macOS Universal 和 WebAssembly。可从 [Releases](https://github.com/mzbgq29-ui/firefly-rs-open/releases) 下载无资产的预编译包。每次主分支构建用 `build-<run-id>` 标识。一并提供的 Linux 测试程序仅用于持有授权模型的集成验证。

当前动作控制器适配由神帝宇编辑的流萤 3.0 PMX。请自行从作者认可的渠道取得授权，并阅读原附规则。创建 `assets/` 目录，准备下列文件。请保留文件名和大小写。

| 类别 | 所需文件 |
| --- | --- |
| 角色和道具 | `流萤3.0.pmx`、`萨姆变身器.pmx`、`武器.pmx` |
| 贴图 | `脸.png`、`头发.png`、`衣服.png`、`表情.png`、`武器.png` |
| 材质 | `toon2.png`、`toon3.png`、`mc1.png`、`mc3.png` |

## 在电脑和手机上看流萤

解压 `firefly-Web-runtime.zip` 后将上述目录放到 `index.html` 同级。解压后进入包含 `index.html` 的目录，使用已有的静态 HTTP 服务器。例如在可信局域网内运行以下命令。

```sh
python3 -m http.server 8080
```

电脑浏览器打开 `http://localhost:8080/`。手机连接同一可信网络，改用电脑的局域网 IP。用完按 Ctrl+C 停止服务。该命令会向局域网开放整个当前目录。只在本机体验时可追加 `--bind 127.0.0.1`。使用支持 WebGL 2 的浏览器，避免直接以 file 协议打开。静态文件可由任意支持 `application/wasm` 的服务器提供，无需安装 npm 或运行开发工具链。

- 右上角打开「演出控制」。动作页控制手势和道具，神情页控制情绪、六种表情、眨眼与元音，舞台页切换灯光、微风、画质、视线和粒子。窄屏默认收起。
- 鼠标左拖或单指旋转，右拖或双指平移，滚轮或捏合缩放。移动光标时眼睛和头部会跟随。轻点发冠、脸颊、手部或身躯、裙摆或发尾触发不同回应。420 毫秒内且位移小于 7 像素算点按，第二个触点会取消点按。
- 右下角相机或 S 保存当前画布 PNG，不带界面。眼睛图标或 Z 进入观赏模式，再点同一位置恢复。全屏功能取决于浏览器权限。台词显示约三秒。
- 网页键盘支持 F1–F4、F5–F8、1–7、左右箭头切换并播放、R、Home、Space、P、C、W、V、M、B、E、L。部分浏览器会保留系统快捷键，触控面板可完成同样操作。

[网页宿主](src/web) 使用 wasm-bindgen、web-sys 和 glow。Rust 负责异步读取文件、PNG 解码、DOM 状态、Pointer Events、RAF、WebGL 2 和画布导出。HTML 仅启动模块，着色器与原生宿主共享。浏览器按 DPR、像素总量与长边限制设置画布，控制高分屏显存占用。WebGL 2 查询浮点扩展以及颜色、深度模板缓冲均支持的 MSAA 采样数。

## 环绕序列与循环影片

原生端的静帧、序列和窗口三种模式共用同一渲染器。以下是 Actions 用于分段出图的单进程参数示例。

```sh
./firefly --render-turntable frames --frames 180 --fps 30 \
  --frame-start 0 --frame-end 180 --size 960x1200 --quality high
```

帧范围左闭右开，默认从 0 到总帧数，编号从 `frame_0000.png` 开始。总帧数 2–36000，帧率 1–120，时长为总帧数除以帧率。相机以帧号除以总帧数计算一周角度，避免首帧重复。循环待机将呼吸、头部摆动、眼神、风场和粒子绑定到整圈相位。每个进程先预热 180 个物理步，再推进到分段起点。一次性演出不保证能循环。

可将帧区间拆为四段，每个进程生成 45 帧，再使用 FFmpeg 将序列编码为循环视频。

## 原生运行

从 Release 下载对应系统的原生包。解压到仓库根目录，或将环境变量 `FIREFLY_ASSETS` 指到资产目录。Windows 使用 `firefly.exe`，Linux 和 macOS 下载后如有必要先用 `chmod +x firefly` 恢复执行位。Linux 通过 X11 或 XWayland 显示，首选 OpenGL 3.3 Core，创建失败会尝试 GLES 3.0。云端验收使用桌面 GL。

```sh
./firefly --size 864x1080 --quality auto
./firefly --inspect > pmx.txt
./firefly --render-still renders/portrait.png --preset waist --size 1280x1600 \
  --quality ultra --time 1.18 --mood 6 --prop henshin
```

隐藏窗口模式用独立 FBO 读回 PNG，仍需图形上下文。Linux 无桌面时用 Xvfb 和 Mesa。

| 参数 | 取值和行为 |
| --- | --- |
| `--render-still FILE.png` | 保存单帧后退出，与序列模式互斥 |
| `--size WxH` | 默认 864x1080，每边 32–8192，受 GPU 和内存限制 |
| `--preset` | full 默认、waist、face、back |
| `--quality` | auto 默认、ultra、high、medium、low |
| `--time` | 起始秒数 0–600，按 60 Hz 从初始姿态推进，默认 0 |
| `--mood` | 1 Calm 平静、2 Warm 温暖、3 Cheerful 欢快、4 Resolute 坚定、5 Concerned 关切、6 Shy 害羞、7 Surprised 惊讶 |
| `--prop` | none 默认、henshin 萨姆变身器、weapon 武器 |
| `--gesture` | idle 呼吸、wave 挥手、cradle 轻捧、turn 转身、guard 警戒、ignition 变身、spin 旋转、curtsey 提裙、thoughtful 托腮、heart 合心、flourish 挥斩、stargaze 眺望。未指定时按道具选 idle、cradle 或 guard |
| `--lighting` | studio 星穹展台（默认）、golden 匹诺康尼暖暮、night 秘密基地萤火夜 |
| `--no-particles` | 关闭萤火粒子 |
| `--inspect` | 直接打印三个模型的结构、骨骼、材质、Morph 和物理数据 |
| `--smoke` | 窗口运行五帧，切换画质并暂停转动相机，用于 CI |
| `-h` / `--help` | 打印帮助 |

## 原生交互

| 输入 | 操作 |
| --- | --- |
| 左键拖动、滚轮、右键或中键拖动 | 环绕、缩放、平移 |
| F1 / F2 / F3 / F4 | 全身、半身、脸部、背面 |
| R / Home / 0、T | 恢复全身、跟随头部 |
| F5 / F6 / F7 / F8 | Ultra、High、Medium、Low |
| 1–7 | 切换情绪，无道具时同时触发对应短动作 |
| ← / →、Enter 或 G、Shift + Enter | 选择动作、短时播放、持续保持 |
| U / I / X | 释放动作，平滑回到相应道具的基础姿态 |
| C | 循环切换展台、暖暮、萤火夜，同时更新主光、发影、背景和粒子配色 |
| V、Y、Z | 切换三种风力、循环六种表情、切换窗口边框。短台词显示在标题栏 |
| W、E、S | 循环道具、切换萤火、保存到 renders/frame_帧号.png |
| F、M | 依次测试 14 种表情、あ い う え お 口型，再按回到自动 |
| L、A、B、K、O | 注视、自动眨眼、立即眨眼、眨眼挤压、视线微动 |
| H、J | 独立切换手部和前臂对裙摆的胶囊碰撞 |
| Space 或 P、Esc | 暂停或继续、退出。暂停可转动相机，动作变化在继续后生效 |

## 分层与设计取舍

- [core](src/core) 只接收字节、模型、时间和相机数据。PMX 2.0/2.1 读取 UTF-16LE 或 UTF-8，位置从左手 Y-up 换到右手 Z-up `(x,z,y)`，旋转轴额外取负。按父骨与付与親依赖排序，先处理 Morph，再进行 FK。BDEF 使用线性混合，SDEF 使用双枢轴和四元数插值，QDEF 使用双四元数。主模型 28,407 顶点、37,686 三角形、34 材质、750 骨骼、66 个 Morph。角色控制器绑定这版骨序，替换不同版本需要重映射。
- [motion](src/core/motion.rs) 用 60 Hz 权重渐变混合程序手势，解析双骨 IK 将脚踝固定到左右足 IK 目标。眼球通过「両目」驱动，跟踪局部相机方向。头发、发带、裙子和外套链使用阻尼角弹簧。手臂胶囊对裙摆进行局部位置修正。读取刚体、关节和软体记录，运行时使用专为流萤调整的轻量求解器，不提供通用 Bullet 模拟或任意 PMX 动作重放。
- [geom](src/core/geom.rs) 在准备阶段按位置焊接描边方向，基于 UV 导数构建发丝方向，脸部向椭球法线混合。逐帧在一次循环中输出变形位置、法线、UV、描边方向、切向和边宽。暂停时 `pose_dirty` 保留已打包 VBO 和阴影，改变画质或尺寸会重建渲染目标。
- [renderer](src/renderer) 用 glow 提交动态 VBO，更新前孤立旧存储。光源投影按变形后包围盒拟合。深度图经遮挡物搜索和可变半径 Poisson 滤波后作用于多段色阶与地面。Toon、MatCap、发丝高光、青碧与金色自发光使用独立权重。皮肤、脸、虹膜和表情分开着色，半透明层保留深度测试并关闭深度写入。反向外壳使用屏幕线宽。硬件解码 sRGB，线性空间执行 MSAA 解析、高斯滤波与五级 HDR 辉光，最后进行 sRGB 编码。
- [native](src/native) 使用 winit、glutin 和 raw-window-handle 处理窗口事件、上下文、资产读取与静帧输出。相较上游的预处理 pack，本项目直接读取 PMX。两者共享固定步长、平台分层、姿态缓存与自适应渲染思路，Rust 代码独立实现，运行不读取上游文件。

| 画质 | MSAA 上限 | 阴影尺寸 | 搜索 + 滤波 | 高斯核 |
| --- | --- | --- | --- | --- |
| Ultra | 8× | 4096 | 16 + 16 | 5×5 |
| High | 4× | 2048 | 16 + 16 | 3×3 |
| Medium | 2× | 1024 | 8 + 8 | 3×3 |
| Low | 关闭 | 512 | 4 + 4 | 1×1 |

根据设备、最大纹理和渲染缓冲尺寸、采样数与各向异性扩展选择初始配置。按实际 FBO 完整性选择 R11F_G11F_B10F、RGBA16F 或 RGBA8，Low 使用 RGBA8。粒子按时间确定性生成。

## 角色光影

以用户提供的流萤实机截图为美术参照。官方截图只在开发时用于对照，不打进程序或仓库。着色器为独立实现，PMX 中没有官方游戏的脸部距离场或分区光照图。

1. 光源空间的全身深度图之外，额外在头部坐标系下对发束做正交深度投影。仅面部与眼睛查询这张小图。头部矩阵同时控制鼻尖色块、眼睑弧线和脸侧明暗过渡。
2. MSAA 场景缓冲用 D24S8 记录最后通过深度测试的发丝样本。在被刘海遮挡且相机朝向面部时，单独绘制眉毛，保持眼睫、脸颊与头饰的前后关系。
3. 按材质与底色生成深影、浅影、暖过渡带、正面和高亮。发冠高光沿局部发束方向变化。长袜使用视角和高度控制靛紫反射，饰边结合 MatCap 和窄高光。勾线按固有色与材质调整。
4. 浮点场景先解析 MSAA，再对线性亮度峰值超过 1 的部分做五级高斯降采样，最小为原图边长的 1/32。按尺度加权合成后压缩高光并执行精确 sRGB OETF。RGBA8 回退关闭 HDR 辉光。

## 云端构建与验收

公开 CI 对三种原生平台执行格式、Clippy、单元测试及 Release 编译，对 `wasm32-unknown-unknown` 执行 Clippy 和 Release 编译，再由 wasm-bindgen 生成浏览器绑定。仓库无需访问任何私有模型、下载凭据或远程模型地址。依赖实际模型的五个测试显式标记为忽略，持有授权资源后可用 `cargo test --locked -- --include-ignored` 执行。原则上请只提交源代码。

## 署名与使用限制

原创代码与着色器采用 [Apache-2.0](LICENSE)。感谢 [Robin in C](https://github.com/maracchi-konoenmuda/12-11-2026-Robin-in-C) 的架构参考。相关版权声明见 [NOTICE](NOTICE)。

流萤模型编辑为神帝宇，版权归 miHoYo 所有。该模型的使用规则禁止二次配布及商业用途，完整条款以作者随模型提供的说明为准。游戏及角色名称仅用于识别兼容对象，项目与官方无隶属或背书关系。
