<div align="center">

# 流萤 · Firefly-RS

**纯 Rust 零引擎 · 跨平台实时 3D 角色驱动与 NPR 渲染器**

[![Live Demo](https://img.shields.io/badge/在线体验-GitHub%20Pages-6366f1?style=flat-square&logo=github)](https://mzbgq29-ui.github.io/firefly-rs-open/)
[![Latest Release](https://img.shields.io/github/v/release/mzbgq29-ui/firefly-rs-open?style=flat-square&label=全平台下载&color=10b981)](https://github.com/mzbgq29-ui/firefly-rs-open/releases/latest)
[![CI](https://github.com/mzbgq29-ui/firefly-rs-open/actions/workflows/ci.yml/badge.svg)](https://github.com/mzbgq29-ui/firefly-rs-open/actions/workflows/ci.yml)
[![Deploy Web](https://github.com/mzbgq29-ui/firefly-rs-open/actions/workflows/deploy-pages.yml/badge.svg)](https://github.com/mzbgq29-ui/firefly-rs-open/actions/workflows/deploy-pages.yml)
[![Rust](https://img.shields.io/badge/Rust-Pure%20Zero--Engine-f97316?style=flat-square&logo=rust)](src/)
[![Platforms](https://img.shields.io/badge/平台-Web%20|%20Android%20APK%20|%20Win%20|%20macOS%20|%20Linux-0ea5e9?style=flat-square)](#-全平台支持)
[![License](https://img.shields.io/badge/License-Apache--2.0-f59e0b?style=flat-square)](LICENSE)

[在线体验](https://mzbgq29-ui.github.io/firefly-rs-open/) · [全平台下载](https://github.com/mzbgq29-ui/firefly-rs-open/releases/latest) · [渲染预览](#-渲染预览) · [核心特性](#-核心特性) · [全平台支持](#-全平台支持) · [快速开始](#-快速开始) · [交互与快捷键](#-交互与快捷键) · [项目架构](#-项目架构) · [版权与署名](#-开源协议与署名)

<br>

<img src="docs/images/showcase.png" alt="流萤 · 星穹档案实时渲染展示" width="90%">

</div>

---

## 简介

**Firefly-RS** 是一个使用 **纯 Rust** 从零编写、不依赖任何游戏引擎（无 Unity / Unreal / Bevy / SDL2）的实时 3D 角色驱动与三渲二（NPR）渲染器。核心骨骼、IK、布料弹簧物理、PMX 解析与 GLSL 着色器完全跨平台共享，一套代码直接编译运行于 **Web（WebAssembly + WebGL 2）、Android 原生 ARM64 APK（OpenGL ES 3.0）、Windows、macOS Universal 与 Linux（OpenGL 3.3 Core）**。

---

## 渲染预览

<div align="center">
<table>
  <tr>
    <td align="center" width="50%">
      <img src="docs/images/golden.jpg" alt="匹诺康尼黄金时刻" width="100%"><br>
      <sub><b>匹诺康尼黄金时刻</b> · 暖金侧逆光与丝绸高光</sub>
    </td>
    <td align="center" width="50%">
      <img src="docs/images/fireflies.jpg" alt="秘密基地萤火夜" width="100%"><br>
      <sub><b>秘密基地萤火夜</b> · 碧蓝夜景与飘浮萤火微粒</sub>
    </td>
  </tr>
</table>

<img src="docs/images/expressions.png" alt="六种原生 PMX 神情" width="90%"><br>
<sub><b>六种原生 PMX 神情</b> · 温柔 / 坚定 / 放松 / 害羞 / 笑眼 / 惊讶（支持自动眨眼、视线跟随与元音口型）</sub>

<br><br>

<img src="docs/images/angles.png" alt="360度多角度实时渲染" width="90%"><br>
<sub><b>360° 多方位实机渲染</b> · 相机空间主光追踪、模板缓冲透发眉毛与屏幕空间轮廓光</sub>
</div>

---

## 核心特性

- **纯 Rust 零引擎架构**：无 C/C++ 图形封装、无第三方游戏引擎；核心二进制不到 **1 MB**（Android 原生 `libfirefly.so` 仅 **959 KB**），桌面端采用纯 Rust `winit` + `glutin` + `glow`，Web 端采用 `wasm-bindgen` + `web-sys`，安卓端直连 OpenGL ES 3.0。
- **实时角色驱动与物理**：
  - 60 Hz 自然呼吸待机与重心微摆、解析 2-Bone 脚部贴地 IK、腕指自然姿态约束
  - 实时弹簧物理驱动银发、发带蝴蝶结、双层外套肩带与百褶裙，配合防穿模接触校正与厚度保持
  - 6 种原生 PMX 表情形态键混合、自动/手动眨眼、眼神与微幅转头视线跟随、あ/い/う/え/お 口型循环
  - 轻点头顶、脸颊、双手、衣摆触发害羞、微笑、眨眼或清风拂动互动
- **星穹铁道风格 NPR 渲染管线**：
  - 完整保留手绘贴图质感，支持相机空间深度差轮廓光、头骨空间发束刘海阴影、模板缓冲半透明透发眉毛
  - GPU 顶点蒙皮（750 根骨骼 `RGBA32F` 骨矩阵纹理 + `Contacts` UBO 接触校正 + 稀疏面部形态键缓冲），静态 VBO 零重传
  - `R11F_G11F_B10F` HDR 管线（自动回退 `RGBA16F` → `RGBA8`）、MSAA 抗锯齿、PCSS 软阴影（待机态隔帧更新）、Early-Z 背景剔除、5 级 HDR Bloom 与电影级高斯滤波
- **完整星穹档案交互界面**：Web 端采用浏览器原生 `ImageBitmap` 解码（WASM 零 PNG 解码依赖 + SIMD128 + `wasm-opt -O3`），Android 端模块化原生触控 HUD 均支持可折叠毛玻璃「观赏设置」面板、无 UI 高清 PNG 截图保存、沉浸全屏与纯净模式。

---

## 全平台支持

### 平台与图形后端

| 平台 | 架构 | 图形后端 | 获取方式 |
| :--- | :--- | :--- | :--- |
| **Web 在线版** | 任意（WebAssembly） | WebGL 2 | [GitHub Pages 直接打开](https://mzbgq29-ui.github.io/firefly-rs-open/) |
| **Android APK** | ARM64 (`arm64-v8a`) | 原生 OpenGL ES 3.0（纯 Rust `libfirefly.so`） | [下载 `firefly-Android-arm64.apk`](https://github.com/mzbgq29-ui/firefly-rs-open/releases/latest) |
| **Windows 10/11** | x86-64 | OpenGL 3.3 Core（纯 Rust `winit` / `glutin`） | [下载 `firefly-Windows-X64.zip`](https://github.com/mzbgq29-ui/firefly-rs-open/releases/latest) |
| **macOS** | Universal（Apple Silicon + Intel） | OpenGL 3.3 Core | [下载 `firefly-macOS-universal.zip`](https://github.com/mzbgq29-ui/firefly-rs-open/releases/latest) |
| **Linux** | x86-64 | OpenGL 3.3 Core / GLES 3.0 | [下载 `firefly-Linux-X64.zip`](https://github.com/mzbgq29-ui/firefly-rs-open/releases/latest) |
| **Web 离线包** | 任意（WASM + 静态页） | WebGL 2 | [下载 `firefly-Web.zip`](https://github.com/mzbgq29-ui/firefly-rs-open/releases/latest) |

### 自适应 GPU 画质分级（支持运行时切换）

| 档位 | 适用设备 | MSAA | 渲染目标 | 阴影贴图 | PCSS 采样 | 电影滤波 |
| :--- | :--- | :---: | :---: | :---: | :---: | :---: |
| **Ultra** (`F5`) | NVIDIA RTX/GTX、AMD RX、Intel Arc | 8× | `R11F_G11F_B10F` + Bloom 5 | 4096² | 16×16 | 5×5 高斯 |
| **High** (`F6`) | Apple M 系列、Intel Iris Xe、高性能核显 | 4× | `R11F_G11F_B10F` + Bloom 5 | 2048² | 16×16 | 3×3 高斯 |
| **Medium** (`F7`) | 主流核显、旗舰手机 GPU（Adreno / Mali） | 2× | `R11F_G11F_B10F` / `RGBA16F` | 1024² | 8×8 | 3×3 高斯 |
| **Low** (`F8`) | 入门设备、软件渲染回退 | 关闭 | `RGBA8` | 512² | 4×4 | 1×1 直出 |

---

## 快速开始

### 1. 浏览器免安装体验（推荐）

直接打开：**[https://mzbgq29-ui.github.io/firefly-rs-open/](https://mzbgq29-ui.github.io/firefly-rs-open/)**

### 2. 下载各设备预编译包

前往 **[Releases 最新版本](https://github.com/mzbgq29-ui/firefly-rs-open/releases/latest)**：
- **安卓手机**：下载 `firefly-Android-arm64.apk` 安装即可离线运行，截图自动保存至相册 `Pictures/Firefly/`。
- **Windows / macOS / Linux**：下载对应压缩包解压后直接运行 `firefly.exe` 或 `./firefly`。
- **Web 离线包**：解压 `firefly-Web.zip` 后运行 `python3 -m http.server 8080`，访问 `http://localhost:8080/`。

### 3. 从源码编译

```bash
# 桌面原生版（需要 Rust 1.85+ 与 OpenGL 环境）
cargo build --release --locked
./target/release/firefly

# 导出高清静帧或 360° 环绕序列
./target/release/firefly --render-still portrait.png --preset face \
  --expression gentle --lighting studio --wind soft --size 1280x1600 --quality ultra

./target/release/firefly --render-turntable frames --frames 180 --fps 30 \
  --size 960x1200 --quality high

# Android ARM64 原生 OpenGL ES 3.0 APK（需要 Android SDK/NDK + aarch64-linux-android）
bash android/build-apk.sh firefly-Android-arm64.apk
```

<details>
<summary>完整命令行参数</summary>

| 参数 | 说明 |
| :--- | :--- |
| `--inspect` | 打印 PMX 模型结构并退出 |
| `--bench` | 无窗口运行 600 帧模拟、CPU 打包与 GPU 矩阵/包围盒基准计时 |
| `--render-still FILE.png` | 导出单张高清静帧 |
| `--render-turntable DIR` | 导出 360° 环绕帧序列（与静帧互斥） |
| `--frames N --fps N` | 序列总帧数与帧率（默认 180 帧、30 fps） |
| `--frame-start N --frame-end N` | 分片渲染半开区间 |
| `--preset` | `full` / `waist` / `face` / `back` |
| `--azimuth DEGREES` | 覆盖初始方位角 |
| `--expression` | `gentle` / `smile` / `shy` / `firm` / `surprised` / `relaxed` |
| `--wind` | `still` / `soft` / `night` |
| `--lighting` | `studio` / `golden` / `night` |
| `--quality` | `auto` / `ultra` / `high` / `medium` / `low` |
| `--size WxH` | 分辨率（默认 `864x1080`，支持 32–8192） |
| `--time SECONDS` | 预推进模拟时间（0–600 秒） |
| `--no-particles` | 关闭萤火微粒 |
| `--smoke` | 窗口与画质切换自检 |

</details>

---

## 交互与快捷键

| 类别 | 鼠标 / 触控 / 快捷键 | 功能 |
| :--- | :--- | :--- |
| **镜头操作** | 左键拖动 / 单指拖动 | 360° 环绕镜头 |
| | 滚轮 / 双指捏合 | 缩放（全身 ↔ 面部特写） |
| | 右键拖动 / 双指拖动 | 平移镜头 |
| | 轻点头顶 / 脸颊 / 双手 / 衣摆 | 触发眨眼、害羞、微笑或微风互动 |
| **机位预设** | `F1` – `F4` · `R` / `Home` | 全身 / 半身 / 面部 / 背面 · 重置镜头 |
| **神情细节** | `1` – `6` · `B` / `A` / `L` / `M` | 切换 6 种神情 · 眨眼 / 自动眨眼 / 视线跟随 / 元音口型 |
| **舞台氛围** | `C` / `V` / `E` · `Space` / `P` | 切换灯光 / 微风 / 萤火微粒 · 暂停或继续 |
| **画质与导出** | `F5` – `F8` · `S` · `Z` | Ultra / High / Medium / Low · 导出无 UI 截图 · 纯净模式 |

---

## 项目架构

```text
.
├── src/
│   ├── core/               # 平台无关纯 Rust 核心（零 OS / GPU 依赖）
│   │   ├── pmx.rs          # PMX 2.0/2.1 模型、骨骼、材质与形态键解析
│   │   ├── rig.rs          # 流萤 3.0 骨骼与表情形态键索引常量
│   │   ├── body.rs         # 分级扁平化 FK、稀疏形态键重置与骨矩阵纹理打包
│   │   ├── ik.rs / hand.rs # 双足 2-Bone IK 与手腕/手指自然约束
│   │   ├── spring.rs       # 预计算头发、蝴蝶结、肩带、裙摆弹簧物理
│   │   ├── skirt.rs        # 栈分配裙摆防穿模与 std140 Contacts UBO
│   │   ├── pupil.rs        # 原生表情混合、眨眼与视线微动
│   │   ├── motion.rs       # 60 Hz 呼吸待机与触控互动反馈
│   │   ├── geom.rs         # 静态 GpuVertex、极值包围盒与 48 B 兼容打包
│   │   ├── interaction.rs  # 跨端统一指针手势与点击命中测试
│   │   └── live_app.rs     # 轨道相机、统一指令解析与 pose_dirty 缓存
│   ├── renderer/           # 跨平台 OpenGL 3.3 / GLES 3.0 / WebGL 2 渲染器
│   │   ├── gpu_profile.rs  # GPU 能力探测、四档画质与多级 FBO 管理
│   │   ├── draw_gl.rs      # Frame/Contacts UBO、GPU 蒙皮、Early-Z 背景与 HDR Bloom
│   │   └── shaders/        # 拆分专精着色器（outline/brow/face/hair/cloth/depth）
│   ├── native/             # 桌面原生宿主（winit + glutin + glow，异步多线程序列帧编码）
│   ├── web/                # WebAssembly 宿主（ImageBitmap 原生贴图解码）
│   └── android/            # Android 原生 OpenGL ES 3.0 JNI 宿主
├── android/                # 模块化 Android UI（MainActivity / HudView / AssetStore / PhotoExporter）
├── web/                    # WebGL 2 极简页面与毛玻璃样式
├── assets/                 # 流萤 3.0 PMX 模型与贴图资源
└── .github/workflows/      # 全平台 CI / Release、Pages 部署与 Studio 验收
```

---

## 开源协议与署名

- **源代码**：本项目所有原创 Rust 代码、着色器与前端/安卓界面代码基于 [**Apache License 2.0**](LICENSE) 开源。
- **架构参考**：渲染管线与跨平台零引擎架构参考自 [Robin in C (Universal)](https://github.com/maracchi-konoenmuda/12-11-2026-Robin-in-C)（Apache-2.0）。
- **模型与角色署名**：
  - 模型：《崩坏：星穹铁道》流萤 3.0
  - 角色、模型及贴图版权归 **miHoYo / HoYoverse** 所有，发布于模之屋《崩坏：星穹铁道》官方，模型编辑：**神帝宇**。
  - 模型与贴图不适用 Apache-2.0 协议，仅用于非商业同人学习与实时渲染技术展示，详见 [NOTICE](NOTICE)。
