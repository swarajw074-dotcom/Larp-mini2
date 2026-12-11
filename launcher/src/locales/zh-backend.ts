// Chinese presentation text for launcher backend messages.
// Keys and captured values are display text only; configuration and process protocols are untouched.

export const zhBackend: Record<string, string> = {
  "Choose a console": "请选择主机配置",
  "Choose a supported resolution": "请选择支持的分辨率",
  "Choose a supported DLSS preset": "请选择支持的 DLSS 预设",
  "Choose a supported DLSS INT8 mode": "请选择支持的 DLSS INT8 模式",
  "Choose a ray tracing mode": "请选择光线追踪模式",
  "Mip bias must be a finite number": "Mip 偏移必须为有限数值",
  "Subrender workers must be between 5 and 8": "子渲染线程数必须在 5 至 8 之间",
  "Stream budget": "流式加载预算",
  "Card budget": "显存预算",
  "DirectStorage cache cap is too large": "DirectStorage 缓存上限过大",
  "Unknown theme": "未知主题",
  "Choose an absolute path": "请选择绝对路径",
  "This drive does not exist": "此驱动器不存在",
  "Choose a folder outside the LARP source tree": "请选择 LARP 源码目录之外的文件夹",
  "Select the VODKA executable (vodka.exe)": "请选择 VODKA 主程序（vodka.exe）",
  "That is the launcher itself (vodka-launcher.exe). Select vodka.exe instead.": "当前选择的是启动器本身（vodka-launcher.exe），请选择 vodka.exe。",
  "Select a shader replacement folder": "请选择着色器替换文件夹",
  "Unknown path field": "未知路径字段",
  "Runtime installation is in progress": "正在安装运行时",
  "An installation is already in progress": "已有安装正在进行",
  "Stop the current LARP operation before installing runtimes": "请先停止当前 LARP 操作，再安装运行时",
  "Another installation or update is already in progress": "已有其他安装或更新正在进行",
  "Stop VODKA before installing an update": "请先停止 VODKA，再安装更新",
  "Unknown link": "未知链接",
  "The Windows folder could not be located": "无法定位 Windows 文件夹",
  "Opening the link in your browser": "在浏览器中打开链接",
  "Creating the logs folder": "创建日志文件夹",
  "Opening the logs folder": "打开日志文件夹",
  "LARP Launcher failed to start": "LARP 启动器启动失败",
  "Destination has no parent directory": "目标路径没有上级目录",
  "Microsoft’s Direct3D 12 runtime.": "Microsoft Direct3D 12 运行时。",
  "Window and controller support.": "提供窗口和控制器支持。",
  "DLSS upscaling for GeForce RTX.": "为 GeForce RTX 提供 DLSS 超分辨率。",
  "NVIDIA DLSS Ray Reconstruction 310.9.16": "NVIDIA DLSS 光线重建 310.9.16",
  "DLSS Ray Reconstruction denoiser (nvngx_dlssd.dll) for GeForce RTX.": "为 GeForce RTX 提供 DLSS 光线重建降噪（nvngx_dlssd.dll）。",
  "DLSS INT8 Accelerator 0.4.3-bugfix2": "DLSS INT8 加速器 0.4.3-bugfix2",
  "Hardware INT8 Tensor Core acceleration for DLSS SR & Ray Reconstruction on GeForce RTX 20/30 (sdli1995/dlssg_for_sm86).": "为 GeForce RTX 20/30 的 DLSS 超分辨率和光线重建提供 INT8 Tensor Core 硬件加速（sdli1995/dlssg_for_sm86）。",
  "FSR upscaling and universal 2× frame generation for any Direct3D 12 GPU.": "为 Direct3D 12 显卡提供 FSR 超分辨率和通用 2 倍帧生成。",
  "XeSS Super Resolution and Frame Generation + XeLL (2× on NVIDIA/AMD, 2×–4× on Intel Arc).": "XeSS 超分辨率、帧生成与 XeLL（NVIDIA / AMD 为 2 倍，Intel Arc 为 2–4 倍）。",
  "Native DLSS frame generation and Reflex (RTX 40/50 native; RTX 20/30 with MFG-Unlocker).": "原生 DLSS 帧生成和 Reflex（RTX 40/50 原生支持，RTX 20/30 需 MFG-Unlocker）。",
  "Unlocks native Streamline DLSS Frame Generation (2×–4×) on GeForce RTX 20/30/40 series (dashdogy/MFG-Unlocker).": "为 GeForce RTX 20/30/40 系列解锁原生 Streamline DLSS 帧生成（2–4 倍，dashdogy/MFG-Unlocker）。",
  "File exceeds the download limit": "文件超出下载大小限制",
  "the runtime archive": "运行时压缩包",
  "Opening the runtime archive": "打开运行时压缩包",
  "Unknown runtime package": "未知运行时软件包",
  "Downloading official archive": "正在下载官方压缩包",
  "Verifying archive files": "正在校验压缩包文件",
  "Installing verified files": "正在安装已验证文件",
  "Choose at least one runtime file": "请至少选择一个运行时文件",
  "Missing file name": "缺少文件名",
  "Creating HTTP client for updater": "创建更新程序 HTTP 客户端",
  "Release is missing vodka-win64.zip": "此版本缺少 vodka-win64.zip",
  "Refusing download from an unknown host": "拒绝从未知主机下载",
  "Release is missing SHA256SUMS.txt — cannot verify update integrity": "此版本缺少 SHA256SUMS.txt，无法校验更新完整性",
  "Refusing checksums from an unknown host": "拒绝使用未知主机提供的校验值",
  "Downloading SHA256SUMS.txt": "下载 SHA256SUMS.txt",
  "Reading SHA256SUMS.txt": "读取 SHA256SUMS.txt",
  "Downloading vodka-win64.zip": "下载 vodka-win64.zip",
  "Update archive exceeds size limit": "更新压缩包超出大小限制",
  "Creating temporary download file": "创建临时下载文件",
  "Reading update archive": "读取更新压缩包",
  "Update archive exceeded size limit": "更新压缩包已超出大小限制",
  "Writing update archive": "写入更新压缩包",
  "Flushing update archive": "保存更新压缩包",
  "Verifying SHA-256 checksum…": "正在校验 SHA-256…",
  "Missing destination parent directory": "缺少目标上级目录",
  "Current launcher path has no parent directory": "当前启动器路径没有上级目录",
  "Opening downloaded ZIP archive": "打开下载的 ZIP 压缩包",
  "Reading ZIP entry": "读取 ZIP 文件项",
  "Downloaded release archive contained no VODKA files": "下载的版本压缩包不含 VODKA 文件",
  "Locating current launcher executable": "定位当前启动器程序",
  "Could not determine VODKA install directory": "无法确定 VODKA 安装目录",
  "Reopening downloaded update archive": "重新打开已下载的更新压缩包",
  "Key binding cannot be empty": "按键绑定不能为空",
  "Stick sensitivity must be between 0.005 and 5.0": "摇杆灵敏度必须在 0.005 至 5.0 之间",
  "1:1 Aim sensitivity must be between 0.00005 and 0.05": "1:1 瞄准灵敏度必须在 0.00005 至 0.05 之间",
  "Sprint mode must be click, hold, tap, or holda": "冲刺模式必须为 click、hold、tap 或 holda",
  "Prompts must be auto, keys, xbox, or playstation": "按键提示必须为 auto、keys、xbox 或 playstation",
  "Vehicle auto-center must be auto, off, or on": "载具视角自动回正必须为 auto、off 或 on",
  "Starting PowerShell": "启动 PowerShell",
  "The change was not made (administrator approval canceled or failed).": "未应用更改（管理员授权已取消或失败）。",
  "Windows pagefile": "Windows 分页文件",
  "System managed: Windows grows it when the game needs more memory.": "由系统管理：游戏需要更多内存时，Windows 会自动扩展分页文件。",
  "Set to System Managed": "设为系统管理",
  "Turned off. The game needs one: crashes with os error 1455 are likely.": "已关闭。游戏需要分页文件，否则容易出现 os error 1455 崩溃。",
  "Could not be read.": "无法读取。",
  "Graphics card": "显卡",
  "Open LarpCity releases": "打开 LarpCity 发布页",
  "NVIDIA driver": "NVIDIA 驱动",
  "Get the latest driver": "获取最新驱动",
  "Settings for your VRAM": "显存适配设置",
  "Series S and Texture Detail −2 levels (fixes textures staying black or blurry on 6 GB cards)": "Series S，并将纹理细节降低两级（改善 6 GB 显卡纹理持续发黑或模糊）",
  "Apply recommended": "应用建议设置",
  "NVIDIA shader cache profile": "NVIDIA 着色器缓存配置",
  "The driver's shader heap is raised for vodka.exe (fewer 0x887A0005 device resets).": "已为 vodka.exe 提高驱动着色器堆上限，可减少 0x887A0005 设备重置。",
  "The driver's shader heap is at its default 512 MB: 8 GB cards can hit 0x887A0005 device resets.": "驱动着色器堆仍为默认的 512 MB，8 GB 显卡可能出现 0x887A0005 设备重置。",
  "Apply NVIDIA profile": "应用 NVIDIA 配置",
  "Could not be checked.": "无法检查。",
  "GPU used by vodka.exe": "vodka.exe 使用的显卡",
  "Set to High performance.": "已设为高性能显卡。",
  "This PC has more than one GPU. Windows may run the game on the integrated one (very slow, or 0xC0000409 crashes).": "此电脑有多块显卡，Windows 可能使用集成显卡运行游戏，导致性能很低或 0xC0000409 崩溃。",
  "Use High performance GPU": "使用高性能显卡",
  "Hardware-accelerated GPU scheduling": "硬件加速 GPU 计划",
  "On (needed for DLSS Frame Generation).": "已开启（DLSS 帧生成所必需）。",
  "Off: DLSS Frame Generation cannot run without it.": "已关闭，DLSS 帧生成需要开启此项。",
  "Turn on": "开启",
  "appdata0.rpf next to game_scarlett_master.exe": "game_scarlett_master.exe 同目录下的 appdata0.rpf",
  "Game files": "游戏文件",
  "Choose the game folder in Settings → Game & Paths first.": "请先在“设置 → 游戏与路径”中选择游戏文件夹。",
  "The files the game checks at start are there.": "游戏启动时检查的文件均已存在。",
  "Shader replacements": "着色器替换",
  "Missing shader-replace folder next to vodka.exe. Extract the full vodka-win64.zip archive (including shader-replace) into one folder.": "vodka.exe 同目录下缺少 shader-replace 文件夹。请将完整 vodka-win64.zip（含 shader-replace）解压到同一文件夹。",
  "Remove foreign shaders": "移除外来着色器",
  "The shader-replace folder has no VODKA shader files. Re-extract shader-replace from vodka-win64.zip.": "shader-replace 中没有 VODKA 着色器文件。请从 vodka-win64.zip 重新解压该文件夹。",
  "Controller remappers": "控制器映射软件",
  "None running. If buttons still feel swapped, turn off Steam Input for VODKA (when added to Steam) and the controller's own remap app (e.g. SCUF).": "未发现运行中的映射软件。若按键仍错位，请关闭 Steam Input（已将 VODKA 添加到 Steam 时）和控制器自带映射软件（如 SCUF）。",
  "Overlays": "叠加显示软件",
  "Memory and disk": "内存与磁盘",
  "Pagefile set to System Managed. Restart Windows to apply it.": "分页文件已设为系统管理，重启 Windows 后生效。",
  "Hardware-accelerated GPU scheduling turned on. Restart Windows to apply it.": "已开启硬件加速 GPU 计划，重启 Windows 后生效。",
  "NVIDIA shader cache profile applied.": "已应用 NVIDIA 着色器缓存配置。",
  "The NVIDIA profile was not applied (administrator approval canceled or failed).": "未应用 NVIDIA 配置（管理员授权已取消或失败）。",
  "Windows refused the GPU preference.": "Windows 拒绝了显卡首选项设置。",
  "vodka.exe now runs on the High performance GPU.": "vodka.exe 现已使用高性能显卡。",
  "Could not find the shader-replace folder to clean.": "未找到要清理的 shader-replace 文件夹。",
  "shader-replace is already clean.": "shader-replace 中没有需要清理的文件。",
  "Chosen folder": "所选文件夹",
  "Copying the saves": "复制存档",
  "Play": "启动游戏",
  "Prepare Shaders": "准备着色器",
  "NVIDIA Shader Profile": "NVIDIA 着色器配置",
  " (Victory / ReVictory shader pack detected)": "（检测到 Victory / ReVictory 着色器包）",
  "Applying NVIDIA driver shader profile (UAC prompt)…": "正在应用 NVIDIA 驱动着色器配置（需要管理员授权）…",
  "NVIDIA driver shader heap profile needs one-time administrator approval.": "NVIDIA 驱动着色器堆配置需要一次管理员授权。",
  "NVIDIA driver shader heap profile applied.": "已应用 NVIDIA 驱动着色器堆配置。",
  "Skipped NVIDIA driver shader heap profile (elevation canceled or failed); continuing launch.": "已跳过 NVIDIA 驱动着色器堆配置（管理员授权已取消或失败），继续启动。",
  "The LARP executable needs a parent directory": "LARP 主程序需要有效的上级目录",
  "VODKA Executable is set to vodka-launcher.exe (the launcher itself). Select vodka.exe in Settings -> Game & Paths.": "VODKA 主程序被设为启动器本身 vodka-launcher.exe。请在“设置 → 游戏与路径”中选择 vodka.exe。",
  "Creating the shader cache directory": "创建着色器缓存目录",
  "Stopping vodka.exe": "正在停止 vodka.exe",
  "An operation is already running": "已有操作正在运行",
  "Game stopped": "游戏已停止",
  "Operation canceled": "操作已取消",
  "Shader translation finished in compatibility mode": "已在兼容模式下完成着色器转换",
  "NVIDIA shader profile needs no changes": "NVIDIA 着色器配置无需更改",
  "NVIDIA shader profile requires administrator rights": "NVIDIA 着色器配置需要管理员权限",
  "Applying NVIDIA shader profile (UAC prompt)…": "正在应用 NVIDIA 着色器配置（需要管理员授权）…",
  "Translating shaders in compatibility mode": "正在兼容模式下转换着色器",
  "This LARP build uses translate --pipelines. Compatibility mode reports shader and pipeline results, and may leave the gameplay cache unchanged.": "此 LARP 版本使用 translate --pipelines。兼容模式会报告着色器和管线结果，可能不会更新游戏运行缓存。",
  "Starting vodka.exe": "正在启动 vodka.exe",
  "Game running": "游戏运行中",
  "Applying NVIDIA shader profile": "正在应用 NVIDIA 着色器配置",
  "Preparing shaders": "正在准备着色器",
  "Windows ran out of virtual memory / pagefile (os error 1455): Your Windows commit limit was exhausted. Set Windows pagefile to System Managed in PC Setup (with 20+ GB free on your Windows drive), close heavy background apps, and restart Windows.": "Windows 虚拟内存 / 分页文件耗尽（os error 1455），已达到内存提交上限。请在“电脑检查”中将分页文件设为系统管理，确保相应磁盘至少剩余 20 GB，关闭占用较高的后台应用并重启 Windows。",
  "Shader preparation crashed (0xC0000005). Click Prepare Shaders again: finished shaders are kept, so it continues where it stopped. If it keeps crashing, update your GPU driver, set your Windows pagefile to System Managed, and close other heavy apps.": "着色器准备过程崩溃（0xC0000005）。请再次点击“准备着色器”，已完成的部分会保留并继续处理。若持续崩溃，请更新显卡驱动，将分页文件设为系统管理并关闭高占用应用。",
  "30-Second Hang Watchdog (0xC0000005): A game frame or shader/pipeline compile stalled for over 30s. Click Play again — compiled shaders are already saved. If it happens mid-game, close heavy background apps and check crashes.log.": "30 秒卡顿监测触发（0xC0000005）：游戏帧或着色器 / 管线编译停滞超过 30 秒。请再次启动游戏，已编译着色器会保留。若发生在游戏中，请关闭高占用后台应用并检查 crashes.log。",
  "Crash (0xC0000005 in AMD shader compiler): Update your AMD Radeon driver, delete the cache folder, and try Series S.": "AMD 着色器编译器崩溃（0xC0000005）：请更新 AMD Radeon 驱动，清理缓存文件夹并尝试 Series S。",
  "Crash (0xC0000005 in NVIDIA / Frame Gen driver): Try turning off Built-in MFG-Unlocker or Frame Generation, and update your NVIDIA driver.": "NVIDIA / 帧生成驱动崩溃（0xC0000005）：请尝试关闭内置 MFG-Unlocker 或帧生成，并更新 NVIDIA 驱动。",
  "Crash (0xC0000005 inside game code): Check that your Windows pagefile is System Managed (at least 2x RAM) and verify your game .rpf files are not corrupted.": "游戏代码崩溃（0xC0000005）：请检查 Windows 分页文件是否由系统管理（至少为内存的 2 倍），并校验游戏 .rpf 文件是否损坏。",
  "Crash (0xC0000005 access violation): Try disabling Built-in MFG-Unlocker in Settings -> Upscaling, ensure Windows pagefile is System Managed, and check crashes.log in Open Logs Folder.": "访问冲突崩溃（0xC0000005）：请尝试在“设置 → 超分辨率”中关闭内置 MFG-Unlocker，确认分页文件由系统管理，并打开日志文件夹检查 crashes.log。",
  "GPU Driver Reset / Device Removed (0x887A0005): On NVIDIA, run Apply NVIDIA Profile in Settings -> Advanced (sets 2 GB shader heap). On 8 GB GPUs, use Series S and close browsers/overlays.": "显卡驱动重置 / 设备丢失（0x887A0005）：NVIDIA 用户请在“设置 → 高级”中应用 NVIDIA 配置（设置 2 GB 着色器堆）。8 GB 显卡请使用 Series S，并关闭浏览器和叠加显示软件。",
  "Out of VRAM / Pagefile or Integrated GPU selected (0xC0000409): Set vodka.exe to High Performance GPU in Windows Graphics Settings, use Series S, and ensure Windows Virtual Memory (pagefile) is System Managed.": "显存 / 分页文件不足，或正在使用集成显卡（0xC0000409）：请在 Windows 图形设置中为 vodka.exe 选择高性能显卡，使用 Series S，并确认分页文件由系统管理。",
  "Game Assertion (0x80000003): Missing data\\ttdb\\graphics\\ttdb_graphics.ttpf in your game folder. Re-verify your game dump.": "游戏断言失败（0x80000003）：游戏目录缺少 data\\ttdb\\graphics\\ttdb_graphics.ttpf，请重新校验游戏文件。",
  "Game Assertion (0x80000003): Missing or corrupted appdata0.rpf. Ensure game_scarlett_master.exe is in the same folder as your .rpf files.": "游戏断言失败（0x80000003）：appdata0.rpf 缺失或损坏。请确保 game_scarlett_master.exe 与 .rpf 文件位于同一目录。",
  "Game Assertion (0x80000003): Series S does not support Native/DLAA upscaler mode. Set Upscaler Mode to Quality or Performance.": "游戏断言失败（0x80000003）：Series S 不支持原生 / DLAA 超分辨率模式，请改为质量或性能模式。",
  "Game Assertion (0x80000003): Corrupted or truncated .rpf archive in your game folder. Re-copy your game files.": "游戏断言失败（0x80000003）：游戏目录中的 .rpf 压缩包损坏或不完整，请重新复制游戏文件。",
  "30-Second Hang Watchdog (0x80000003): First-time shader/pipeline compile took over 30s. Simply click Play again — compiled shaders are already saved!": "30 秒卡顿监测触发（0x80000003）：首次着色器 / 管线编译超过 30 秒。请再次启动游戏，已编译的着色器会保留。",
  "Game Assertion / Breakpoint (0x80000003): Check data\\7952987A\\crashes.log for the +0x offset, or verify your game files.": "游戏断言 / 断点异常（0x80000003）：请查看 data\\7952987A\\crashes.log 中的 +0x 偏移信息，或校验游戏文件。",
  "Unsupported GPU (exit 78): Your GPU does not support DirectX 12 Hardware Ray Tracing (DXR), which GTA VI requires (RTX 20-series / RX 6000-series or newer).": "显卡不受支持（退出码 78）：显卡不支持 GTA VI 所需的 DirectX 12 硬件光线追踪（DXR），需要 RTX 20 / RX 6000 系列或更新显卡。",
  "The GPU driver reset: run Apply NVIDIA Profile in Settings -> Advanced, use Series S on 8 GB cards, and close browsers and overlays.": "显卡驱动已重置：请在“设置 → 高级”中应用 NVIDIA 配置；8 GB 显卡请使用 Series S，并关闭浏览器和叠加显示软件。",
  "D3D12 / Agility SDK initialization failed: open Runtimes -> verify Direct3D 12 Agility SDK, set vodka.exe to High Performance NVIDIA GPU in Windows Graphics Settings, and close overlays (RivaTuner/MSI Afterburner).": "D3D12 / Agility SDK 初始化失败：请在“运行时”中校验 Direct3D 12 Agility SDK，在 Windows 图形设置中为 vodka.exe 选择高性能 NVIDIA 显卡，并关闭 RivaTuner / MSI Afterburner 等叠加显示软件。",
  "Windows ran out of memory: set your pagefile to System Managed and close other heavy apps.": "Windows 内存耗尽：请将分页文件设为系统管理，并关闭其他高占用应用。",
  "It came from DLSS / Frame Generation: turn off Built-in MFG-Unlocker or Frame Generation and update your NVIDIA driver.": "错误来自 DLSS / 帧生成：请关闭内置 MFG-Unlocker 或帧生成，并更新 NVIDIA 驱动。",
  "Update your GPU driver, try with Frame Generation and Built-in MFG-Unlocker off, and click Play again. If it keeps happening, report it on GitHub with your logs (Console -> Open Logs Folder).": "请更新显卡驱动，关闭帧生成和内置 MFG-Unlocker 后再次启动。若持续出现，请附日志在 GitHub 反馈（控制台 → 打开日志文件夹）。",
  "Choose a supported launcher language": "请选择支持的启动器语言",
  "Choose a supported game language": "请选择支持的游戏语言",
  "DLSS where the card has it, else FSR": "显卡支持时使用 DLSS，否则使用 FSR",
  "LarpCity (AppData)": "LarpCity（应用数据目录）",
  "Resolution": "分辨率",
  "Output size the title renders at: its window, its back buffers and the targets sized from the output (the render size is a part of it).": "游戏窗口、后备缓冲区和相关渲染目标的输出尺寸。",
  "Window mode": "窗口模式",
  "Borderless: fills the whole monitor with Direct Flip and instant Alt+Tab (default). Windowed: standard movable window with a frame. Alt+Enter toggles while playing.": "无边框模式填满显示器，支持 Direct Flip 和快速 Alt+Tab；窗口模式可移动并带边框。游戏中可按 Alt+Enter 切换。",
  "HDR10": "HDR10",
  "HDR10 output (BT.2020 PQ). Requires Windows HDR turned on for your display; falls back cleanly to SDR otherwise.": "使用 BT.2020 PQ 的 HDR10 输出。需要在 Windows 中为显示器开启 HDR，否则自动使用 SDR。",
  "Frame-rate cap": "帧率上限",
  "Frames a second the title aims for: the frame interval it asks for and the least step of its game clock.": "游戏的目标帧率，同时影响请求的帧间隔和游戏时钟的最小步长。",
  "Upscaler": "超分辨率",
  "What upscales the picture: NVIDIA DLSS, or AMD FSR (FSR 4 on the AMD cards that have it, else FSR 3.1), in place of the title's own, which renders at two thirds of the output size (off).": "使用 NVIDIA DLSS 或 AMD FSR 提升分辨率。关闭时使用游戏原生方案，以输出尺寸的三分之二渲染。",
  "Upscaler mode": "超分辨率模式",
  "Render size while DLSS or FSR upscales, each side as a part of the output's: native 1.0 (DLAA under DLSS, Native AA under FSR; Series X only, needs the most VRAM), ultra quality 0.77, quality 0.667, balanced 0.58, performance 0.5, ultra performance 0.333, to the nearest multiple of 16 pixels.": "内部渲染比例：原生 100%（DLAA / Native AA，仅 Series X，显存需求最高）、超高质量 77%、质量 66.7%、平衡 58%、性能 50%、极致性能 33.3%。尺寸取最接近的 16 像素倍数。",
  "Upscaler sharpening": "超分辨率锐化",
  "Sharpening strength for the upscaled picture (off to 1.0): runs AMD RCAS or CAS under DLSS, FSR's own RCAS under FSR, none with the title's own upscaler.": "锐化强度从关闭到 1.0。DLSS 使用 RCAS 或 CAS，FSR 使用自身 RCAS；游戏原生超分辨率不应用此锐化。",
  "DLSS sharpener": "DLSS 锐化滤镜",
  "Sharpening filter used with DLSS: AMD RCAS (anti-ringing + denoise, default) or AMD CAS (contrast-adaptive micro-contrast). Switches live.": "RCAS 抑制边缘振铃并降噪（默认），CAS 增强局部对比度。可实时切换。",
  "Ray Reconstruction": "光线重建",
  "Use DLSS to denoise ray-traced reflections and shadows. Requires nvngx_dlssd.dll. The title's spatial filters are configured at startup.": "使用 DLSS 为光追反射和阴影降噪，需要 nvngx_dlssd.dll。游戏的空间滤波器在启动时配置。",
  "Frame generation": "帧生成倍率",
  "Pictures generated between the title's frames: one, two or three to each (2x to 4x; FSR is 2x; XeSS is 2x on NVIDIA/AMD and up to 4x on Intel Arc). Needs DLSS, FSR or XeSS upscaling.": "在游戏帧之间生成额外画面。DLSS 支持 2–4 倍，FSR 为 2 倍；XeSS 在 NVIDIA / AMD 上为 2 倍，Intel Arc 上最高 4 倍。需要启用对应超分辨率。",
  "Frame generator": "帧生成技术",
  "What generates the pictures between the title's frames: NVIDIA DLSS frame generation (Streamline; RTX 40/50 or MFG-Unlocker), AMD FSR (2x on any card), or Intel XeSS (2x on NVIDIA/AMD, 2x-4x on Intel Arc; libxess_fg.dll + libxell.dll in xess\\ beside vodka.exe; takes effect on restart).": "选择 NVIDIA DLSS（Streamline，RTX 40/50 或 MFG-Unlocker）、AMD FSR（2 倍）或 Intel XeSS。XeSS 需要 xess 目录中的 libxess_fg.dll 和 libxell.dll，重启生效。",
  "NVIDIA Reflex": "NVIDIA Reflex",
  "The driver starts each frame's game tick as late as the card can take the frame, so what the pad does shows sooner. Boost also holds the card at its highest clock. NVIDIA cards.": "让游戏尽可能晚地开始每帧处理，降低操作延迟。增强模式还会保持显卡最高频率。仅适用于 NVIDIA。",
  "Texture detail": "纹理细节",
  "Streamed textures one or two levels coarser than the title asks for, at every distance: each level down takes about three quarters off the nearest textures' memory on the card. For a card whose memory fills (the VRAM row of the panel, F9).": "将流式纹理降低一或两级。每降低一级，近处纹理的显存占用约减少四分之三。适合显存不足时使用，可按 F9 查看显存。",
  "Depth of field": "景深",
  "Experimental. Off: no depth-of-field blur, everything stays in focus.": "实验性功能。关闭后移除景深模糊，让画面始终清晰。",
  "First-person view": "第一人称视角",
  "Switches to the character's view on foot and while driving. F7 also toggles it. Game build 1.0.2.1 only.": "步行和驾驶时使用角色视角，也可按 F7 切换。仅支持游戏版本 1.0.2.1。",
  "Vignette": "暗角",
  "Experimental. Off: the corners of the picture are not darkened (the final pass runs a little slower).": "实验性功能。关闭后不再压暗画面角落，最终处理阶段会略慢。",
  "Aim and speed vignette": "瞄准与速度暗角",
  "Experimental, game build 1.0.2.1 only. Off: no dark vignette when aiming or moving fast; the exposure then stays as it is too.": "实验性功能，仅支持游戏版本 1.0.2.1。关闭后移除瞄准和高速移动时的暗角，同时保持曝光不变。",
  "Dark screen edges": "屏幕边缘压暗",
  "Experimental, partial: if square blocks show, turn it back on. Off: the top, bottom and sides are not darkened.": "实验性功能，尚不完整。关闭后移除上下和两侧的暗边；出现方块异常时请重新开启。",
  "Heat haze": "热浪扭曲",
  "Experimental. Off: skips heat shimmer distortion while keeping sky and atmosphere intact.": "实验性功能。关闭后移除热空气造成的画面扭曲，保留天空和大气效果。",
  "Draw distance scale": "绘制距离比例",
  "Scales object and grass detail distances and raises small-object culling below 100% to cut CPU draw calls live.": "实时调整物体和草地的细节距离。低于 100% 时更早剔除小物体，减少 CPU 绘制调用。",
  "Crowd density": "行人密度",
  "Scales ambient pedestrian and scenario spawn density live (0% to 150%) to cut CPU AI and draw load (1.0.2.1).": "实时调整环境行人和场景行人的生成密度（0%–150%），降低 CPU 的 AI 和绘制负载。需要游戏版本 1.0.2.1。",
  "Traffic density": "车流密度",
  "Scales road and parked vehicle spawn density live (0% to 150%) to cut CPU simulation and draw load (1.0.2.1).": "实时调整道路及停放车辆的生成密度（0%–150%），降低 CPU 模拟和绘制负载。需要游戏版本 1.0.2.1。",
  "Render scale (title's)": "游戏原生渲染比例",
  "The title's own render size as a part of the output size; while DLSS or FSR upscales its size is used instead.": "游戏内部渲染尺寸相对于输出尺寸的比例。启用 DLSS 或 FSR 时使用对应超分辨率的比例。",
  "Temporal anti-aliasing": "时间抗锯齿",
  "The title's temporal anti-aliasing: 0 turns it off, above 0 on (1 is the title's default).": "游戏原生时间抗锯齿。0 为关闭，大于 0 为开启，游戏默认值为 1。",
  "Motion blur": "动态模糊",
  "The title's motion blur.": "游戏原生动态模糊。",
  "Motion blur limit": "动态模糊长度上限",
  "Longest blur, the limit of the motion blur's length (the title's default is 16).": "限制动态模糊的最大长度，游戏默认值为 16。",
  "Motion blur scale": "动态模糊强度",
  "Strength of the motion blur, a factor on its length (the title's default is 1).": "动态模糊长度的倍率，游戏默认值为 1。",
  "Gamma": "伽马",
  "The picture's gamma, 2.4 at the title's default of 15 (gamma x 0.0533 + 1.6).": "画面伽马值。游戏默认参数 15 对应伽马 2.4，计算方式为参数 × 0.0533 + 1.6。",
  "Sync interval": "同步间隔",
  "Display refreshes a frame; it sets the frame rate only while the frame-rate cap is 0.": "每帧对应的显示器刷新次数。仅在帧率上限为 0 时控制帧率。",
  "Desired frame rate": "期望帧率",
  "A frame rate the title keeps beside the cap; no reader of it was found.": "游戏在帧率上限之外保存的帧率参数，尚未找到读取它的代码。",
  "Sun shadow quality": "太阳阴影质量",
  "Quality of the sun's shadows.": "太阳投射阴影的质量。",
  "Global illumination quality": "全局光照质量",
  "Quality of the global illumination.": "全局光照的质量。",
  "Graphics quality preset": "画质预设",
  "The title's graphics preset number; no reader of it was found.": "游戏画质预设的编号，尚未找到读取它的代码。",
  "Lighting quality": "光照质量",
  "Quality of the lighting.": "光照的质量。",
  "Local shadow quality": "局部阴影质量",
  "Quality of the shadows of local lights.": "局部光源投射阴影的质量。",
  "Mirror quality": "镜面质量",
  "Quality of mirror reflections.": "镜面反射的质量。",
  "Particle quality": "粒子质量",
  "Quality of particles.": "粒子效果的质量。",
  "Reflection quality": "反射质量",
  "Quality of reflections.": "反射效果的质量。",
  "Subsurface scattering": "次表面散射",
  "Quality of subsurface scattering (skin and the like).": "皮肤等材质的次表面散射质量。",
  "Tessellation": "曲面细分",
  "Tessellation level.": "曲面细分等级。",
  "Texture quality": "纹理质量",
  "Texture quality; no reader of it was found.": "纹理质量，尚未找到读取它的代码。",
  "Volumetrics quality": "体积效果质量",
  "Quality of volumetric effects (fog, light shafts).": "雾、光柱等体积效果的质量。",
  "Water quality": "水体质量",
  "Quality of water.": "水体效果的质量。",
  "Asynchronous compute": "异步计算",
  "Lets the title run work on its asynchronous compute queue.": "允许游戏通过异步计算队列执行任务。",
  "Light through thin surfaces": "薄表面透光",
  "Quality of light through thin surfaces (leaves, cloth).": "树叶、布料等薄表面的透光质量。",
  "Ray-tracing structure quality": "光追结构质量",
  "Quality of the ray-tracing structures.": "光线追踪加速结构的质量。",
  "Damage models": "损伤模型",
  "Damage models of vehicles and objects.": "车辆和物体的损伤模型。",
  "Decal quality": "贴花质量",
  "Quality of decals.": "贴花效果的质量。",
  "Decoration texture shift": "装饰纹理降级",
  "Resolution of decoration textures, as a power-of-two shift down.": "以 2 的幂次降低装饰纹理的分辨率。",
  "Deep surface quality": "可变形表面质量",
  "Quality of deep surfaces (snow, mud, sand that deforms).": "雪、泥、沙等可变形表面的质量。",
  "Sun screen-space shadows": "太阳屏幕空间阴影",
  "Quality of the sun's screen-space shadows.": "太阳光屏幕空间阴影的质量。",
  "Fur display quality": "毛皮质量",
  "Quality of fur.": "毛皮显示的质量。",
  "Grass detail distance": "草地细节距离",
  "Distance scale of grass detail.": "草地细节显示距离的倍率。",
  "Hair memory budget": "毛发显存预算",
  "Memory budget of hair on the card.": "毛发可使用的显存预算。",
  "Hair simulation quality": "毛发模拟质量",
  "Quality of the hair simulation.": "毛发物理模拟的质量。",
  "Object detail distance": "物体细节距离",
  "Distance scale of object detail.": "物体细节显示距离的倍率。",
  "Texture distance, all": "全部纹理距离",
  "Texture detail distance scale, all textures.": "所有纹理的细节显示距离倍率。",
  "Texture distance, high mat.": "高精度材质纹理距离",
  "Texture detail distance scale, high-detail materials.": "高精度材质的纹理细节显示距离倍率。",
  "Texture distance, medium mat.": "中精度材质纹理距离",
  "Texture detail distance scale, medium-detail materials.": "中精度材质的纹理细节显示距离倍率。",
  "Texture distance, low mat.": "低精度材质纹理距离",
  "Texture detail distance scale, low-detail materials.": "低精度材质的纹理细节显示距离倍率。",
  "Texture distance, buildings": "建筑纹理距离",
  "Texture detail distance scale, buildings.": "建筑纹理的细节显示距离倍率。",
  "Texture distance, objects": "物体纹理距离",
  "Texture detail distance scale, objects.": "物体纹理的细节显示距离倍率。",
  "Texture distance, HD models": "高精度模型纹理距离",
  "Texture detail distance scale, high-detail models.": "高精度模型纹理的细节显示距离倍率。",
  "Texture distance, lone HD": "独立高精度模型纹理距离",
  "Texture detail distance scale, high-detail models without a parent.": "没有父模型的高精度模型纹理显示距离倍率。",
  "Texture distance, distant": "远景纹理距离",
  "Texture detail distance scale, distant models.": "远景模型纹理的细节显示距离倍率。",
  "Small object cull size": "小物体剔除尺寸",
  "Size under which small objects are not drawn.": "尺寸低于此阈值的小物体不再绘制。",
  "Texture upgrades a frame": "每帧纹理升级数",
  "Texture detail upgrades the streamer makes a frame at most.": "纹理流式加载器每帧最多提升的纹理细节数量。",
  "Texture streaming quality": "纹理流式加载质量",
  "Quality of texture streaming.": "纹理流式加载的质量。",
  "Lens flare resolution shift": "镜头光晕降级",
  "Resolution of lens flares, as a power-of-two division of the screen.": "以 2 的幂次降低镜头光晕相对于屏幕的分辨率。",
  "People texture limit": "人物纹理上限",
  "Highest texture quality of people.": "人物纹理的最高质量。",
  "People props texture limit": "人物配件纹理上限",
  "Highest texture quality of people's props.": "人物配件纹理的最高质量。",
  "Parallax occlusion quality": "视差遮蔽质量",
  "Quality of parallax occlusion mapping.": "视差遮蔽贴图的质量。",
  "Ray-traced sun shadows": "光追太阳阴影",
  "Ray-traced shadows of the sun.": "使用光线追踪生成太阳阴影。",
  "Ray-traced local shadows": "光追局部阴影",
  "Ray-traced shadows of local lights.": "使用光线追踪生成局部光源阴影。",
  "Ray-traced distant lights": "光追远处光源",
  "Ray-traced shadows of distant lights.": "使用光线追踪生成远处光源阴影。",
  "Ray-traced moving shadows": "光追动态阴影",
  "Ray-traced shadows of moving objects.": "使用光线追踪生成运动物体阴影。",
  "See-through shadow quality": "透明表面阴影质量",
  "Quality of shadows of see-through surfaces.": "透明表面投射阴影的质量。",
  "Tinted see-through shadows": "透明表面彩色阴影",
  "Tinted shadows of see-through surfaces.": "透明表面投射的带颜色阴影。",
  "Grass shadows": "草地阴影",
  "Quality of grass shadows.": "草地阴影的质量。",
  "Long shadows": "长阴影",
  "Long shadows.": "启用长阴影。",
  "Particle shadows": "粒子阴影",
  "Shadows of particles.": "粒子投射的阴影。",
  "Soft shadows": "柔和阴影",
  "Soft shadows.": "阴影边缘的柔化质量。",
  "Sharpening strength (adv.)": "高级锐化强度",
  "A second sharpening strength, of the advanced part; no reader of it was found.": "高级设置中的另一项锐化强度，尚未找到读取它的代码。",
  "Screen-space samples": "屏幕空间采样数",
  "Samples of the screen-space reflection and occlusion.": "屏幕空间反射和遮蔽的采样数量。",
  "Transfer queues": "传输队列",
  "Lets the title use its transfer queues.": "允许游戏使用传输队列。",
  "Tree quality": "树木质量",
  "Quality of trees.": "树木的质量。",
  "Tree tessellation": "树木曲面细分",
  "Tessellation of trees.": "启用树木曲面细分。",
  "Imposter quality": "远景替身质量",
  "Quality of imposters (flat stand-ins for distant objects).": "远处物体的平面替身质量。",
  "Vehicle detail bias": "车辆细节偏移",
  "Detail bias of vehicles.": "车辆细节等级的偏移量。",
  "Vehicle texture limit": "车辆纹理上限",
  "Highest texture quality of vehicles.": "车辆纹理的最高质量。",
  "High-detail vehicles": "高精度车辆数量",
  "Vehicles in high detail at once.": "同时以高精度显示的车辆数量。",
  "Volumetric lighting quality": "体积光照质量",
  "Quality of the lighting of volumetric effects.": "体积效果的光照质量。",
  "Volumetric full resolution": "体积效果完整分辨率",
  "Ray marching of volumetric effects at an unclamped resolution.": "以不受限制的分辨率执行体积效果光线步进。",
  "Water lighting quality": "水体光照质量",
  "Quality of the lighting of water.": "水体的光照质量。",
  "Water reflection width": "水体反射宽度",
  "Width of the water reflection.": "水体反射画面的宽度。",
  "Water reflection height": "水体反射高度",
  "Height of the water reflection.": "水体反射画面的高度。",
  "Water screen-space reflection": "水体屏幕空间反射",
  "Screen-space reflections on water.": "水面的屏幕空间反射。",
  "Water simulation quality": "水体模拟质量",
  "Quality of the water simulation.": "水体物理模拟的质量。",
  "Water wave simulation": "水面波浪模拟",
  "Quality of the water surface wave simulation.": "水面波浪模拟的质量。",
  "Water tessellation": "水体曲面细分",
  "Tessellation of water.": "水体曲面细分的质量。",
  "Weapon texture limit": "武器纹理上限",
  "Highest texture quality of weapons.": "武器纹理的最高质量。",
  "Height-map shadow quality": "高度图阴影质量",
  "Quality of the world height-map shadows.": "世界高度图生成阴影的质量。",
  "Map multisampling": "地图多重采样",
  "Multisampling of the map.": "地图的多重采样抗锯齿。",
  "Variable-rate shading": "可变速率着色",
  "Variable-rate shading.": "启用可变速率着色。",
  "Time-of-day quality": "时段效果质量",
  "Quality of the time-of-day effects.": "不同时间段环境效果的质量。",
  "Texture level bias": "纹理层级偏移",
  "Texture level bias added by hand (below 0 sharper, above 0 blurrier).": "手动偏移纹理层级：小于 0 更清晰，大于 0 更模糊。"
}

// Only nested human-readable messages opt in to translation. All other captures
// (including paths, filenames, versions, hashes and setting keys) remain verbatim.
export const zhBackendTemplates: readonly {
  source: string
  target: string
  translateParameters?: readonly number[]
}[] = [
  {
    "source": "Reading {0}",
    "target": "读取 {0}"
  },
  {
    "source": "Opening {0}",
    "target": "打开 {0}"
  },
  {
    "source": "Creating {0}",
    "target": "创建 {0}"
  },
  {
    "source": "Replacing {0}",
    "target": "替换 {0}"
  },
  {
    "source": "{0} must be a positive number of MB",
    "translateParameters": [0],
    "target": "{0}必须为正数，单位为 MB"
  },
  {
    "source": "Invalid theme color {0}",
    "target": "主题颜色 {0} 无效"
  },
  {
    "source": "{0} is a file",
    "target": "{0} 是文件"
  },
  {
    "source": "Select the folder containing {0}",
    "target": "请选择包含 {0} 的文件夹"
  },
  {
    "source": "Select an existing .{0} file",
    "target": "请选择已存在的 .{0} 文件"
  },
  {
    "source": "Unknown setting {0}",
    "target": "未知设置 {0}"
  },
  {
    "source": "{0} is a launch setting",
    "target": "{0} 是启动时设置"
  },
  {
    "source": "Invalid value for {0}",
    "translateParameters": [0],
    "target": "{0} 的值无效"
  },
  {
    "source": "SHA-256 mismatch for {0}. Expected {1}, received {2}",
    "target": "{0} 的 SHA-256 不匹配。预期为 {1}，实际为 {2}"
  },
  {
    "source": "Downloading {0}",
    "target": "下载 {0}"
  },
  {
    "source": "{0} exceeds the download size limit",
    "target": "{0} 超出下载大小限制"
  },
  {
    "source": "{0} exceeds the file size limit",
    "target": "{0} 超出文件大小限制"
  },
  {
    "source": "Finding {0} in the runtime archive",
    "target": "在运行时压缩包中查找 {0}"
  },
  {
    "source": "Installing {0}",
    "target": "安装 {0}"
  },
  {
    "source": "Verifying {0}",
    "target": "正在校验 {0}"
  },
  {
    "source": "{0} is not a verified file or archive for {1}",
    "target": "{0} 不是 {1} 的已验证文件或压缩包"
  },
  {
    "source": "SHA-256 mismatch: {0} does not match a file for {1}",
    "target": "SHA-256 不匹配：{0} 不符合 {1} 的文件校验值"
  },
  {
    "source": "Could not check for updates. GitHub: {0}. git.gtahub.st: {1}",
    "translateParameters": [0, 1],
    "target": "无法检查更新。GitHub：{0}。git.gtahub.st：{1}"
  },
  {
    "source": "Checking {0} for VODKA updates",
    "target": "正在从 {0} 检查 VODKA 更新"
  },
  {
    "source": "{0} returned HTTP {1}",
    "target": "{0} 返回 HTTP {1}"
  },
  {
    "source": "Reading the {0} release response",
    "target": "读取 {0} 的发布响应"
  },
  {
    "source": "Parsing the {0} release metadata",
    "target": "解析 {0} 的发布信息"
  },
  {
    "source": "Fetching checksums for v{0}…",
    "target": "正在获取 v{0} 的校验值…"
  },
  {
    "source": "SHA256SUMS.txt download returned HTTP {0}",
    "target": "下载 SHA256SUMS.txt 时返回 HTTP {0}"
  },
  {
    "source": "SHA256SUMS.txt did not contain a SHA-256 entry for {0}",
    "target": "SHA256SUMS.txt 不含 {0} 的 SHA-256 校验值"
  },
  {
    "source": "Downloading VODKA v{0}…",
    "target": "正在下载 VODKA v{0}…"
  },
  {
    "source": "Update download returned HTTP {0}",
    "target": "下载更新时返回 HTTP {0}"
  },
  {
    "source": "SHA-256 mismatch for {0}: expected {1}, got {2}",
    "target": "{0} 的 SHA-256 不匹配：预期为 {1}，实际为 {2}"
  },
  {
    "source": "Creating folder {0}",
    "target": "创建文件夹 {0}"
  },
  {
    "source": "Creating temp file in {0}",
    "target": "在 {0} 中创建临时文件"
  },
  {
    "source": "Writing {0}",
    "target": "写入 {0}"
  },
  {
    "source": "Could not replace {0} — close VODKA / the game before updating",
    "target": "无法替换 {0}，请关闭 VODKA 和游戏后再更新"
  },
  {
    "source": "Replacing {0}: {1}",
    "translateParameters": [1],
    "target": "替换 {0}：{1}"
  },
  {
    "source": "Staging {0}",
    "target": "暂存 {0}"
  },
  {
    "source": "Backing up running launcher in {0} before replacement",
    "target": "替换前将正在运行的启动器备份到 {0}"
  },
  {
    "source": "Installing updated {0}",
    "target": "安装更新后的 {0}"
  },
  {
    "source": "Archive member {0} exceeds size limit",
    "target": "压缩包中的 {0} 超出大小限制"
  },
  {
    "source": "Extracting {0}",
    "target": "解压 {0}"
  },
  {
    "source": "Archive member {0} exceeded size limit",
    "target": "压缩包中的 {0} 已超出大小限制"
  },
  {
    "source": "VODKA v{0} is already up to date",
    "target": "VODKA v{0} 已是最新版本"
  },
  {
    "source": "Download from GitHub failed ({0}); the mirror could not be reached either ({1})",
    "translateParameters": [0, 1],
    "target": "从 GitHub 下载失败（{0}），镜像站也无法访问（{1}）"
  },
  {
    "source": "Download from GitHub failed ({0}); the mirror does not have v{1} yet",
    "translateParameters": [0],
    "target": "从 GitHub 下载失败（{0}），镜像站尚未提供 v{1}"
  },
  {
    "source": "Installing VODKA v{0}…",
    "target": "正在安装 VODKA v{0}…"
  },
  {
    "source": "Updated to v{0} — restarting VODKA…",
    "target": "已更新到 v{0}，正在重启 VODKA…"
  },
  {
    "source": "Relaunching {0}",
    "target": "重新启动 {0}"
  },
  {
    "source": "Invalid hex virtual key code: {0}",
    "target": "无效的十六进制虚拟键码：{0}"
  },
  {
    "source": "Virtual key code must be between 0x01 and 0xFE: {0}",
    "target": "虚拟键码必须在 0x01 至 0xFE 之间：{0}"
  },
  {
    "source": "Unsupported key binding: {0}",
    "target": "不支持的按键绑定：{0}"
  },
  {
    "source": "bindings.ini line {0}: expected Key = Value",
    "target": "bindings.ini 第 {0} 行：应为 Key = Value 格式"
  },
  {
    "source": "bindings.ini line {0}: invalid Sensitivity",
    "target": "bindings.ini 第 {0} 行：Sensitivity 无效"
  },
  {
    "source": "bindings.ini line {0}: invalid AimSensitivity",
    "target": "bindings.ini 第 {0} 行：AimSensitivity 无效"
  },
  {
    "source": "bindings.ini line {0}: invalid NativeAim",
    "target": "bindings.ini 第 {0} 行：NativeAim 无效"
  },
  {
    "source": "bindings.ini line {0}: invalid InvertY",
    "target": "bindings.ini 第 {0} 行：InvertY 无效"
  },
  {
    "source": "bindings.ini line {0}: invalid MenuMouse",
    "target": "bindings.ini 第 {0} 行：MenuMouse 无效"
  },
  {
    "source": "bindings.ini line {0}: invalid Prompts",
    "target": "bindings.ini 第 {0} 行：Prompts 无效"
  },
  {
    "source": "bindings.ini line {0}: invalid KeyboardDriving",
    "target": "bindings.ini 第 {0} 行：KeyboardDriving 无效"
  },
  {
    "source": "bindings.ini line {0}: invalid VehicleAutoCenter",
    "target": "bindings.ini 第 {0} 行：VehicleAutoCenter 无效"
  },
  {
    "source": "bindings.ini line {0}: invalid NativeActions",
    "target": "bindings.ini 第 {0} 行：NativeActions 无效"
  },
  {
    "source": "bindings.ini line {0}: invalid WheelWeaponSwitch",
    "target": "bindings.ini 第 {0} 行：WheelWeaponSwitch 无效"
  },
  {
    "source": "bindings.ini line {0}: invalid SprintMode",
    "target": "bindings.ini 第 {0} 行：SprintMode 无效"
  },
  {
    "source": "bindings.ini line {0}: unknown binding '{1}'",
    "target": "bindings.ini 第 {0} 行：未知绑定 '{1}'"
  },
  {
    "source": "bindings.ini line {0}: invalid key",
    "target": "bindings.ini 第 {0} 行：按键无效"
  },
  {
    "source": "Unknown keybind action '{0}'",
    "target": "未知按键动作 '{0}'"
  },
  {
    "source": "System managed, but only {0} GB free on {1} — Windows needs ~20 GB free to grow the pagefile or the game can crash with os error 1455.",
    "target": "已由系统管理，但 {1} 仅剩 {0} GB。Windows 需要约 20 GB 可用空间来扩展分页文件，否则游戏可能报错 os error 1455。"
  },
  {
    "source": "Custom, up to {0} GB.",
    "target": "自定义，最大 {0} GB。"
  },
  {
    "source": "Custom and small (up to {0} GB; commit limit ~{1} GB). The game and shader compiler can crash with os error 1455 / 0xC0000409 when commit runs out.",
    "target": "自定义容量过小（最大 {0} GB，提交上限约 {1} GB）。耗尽后游戏或着色器编译器可能报错 os error 1455 / 0xC0000409。"
  },
  {
    "source": "{0} · {1} GB VRAM",
    "target": "{0} · {1} GB 显存"
  },
  {
    "source": "{0}. VODKA is tuned and tested on NVIDIA only; AMD cards often crash in the shader compiler. LarpCity has a separate AMD build.",
    "translateParameters": [0],
    "target": "{0}。VODKA 仅针对 NVIDIA 优化和测试；AMD 显卡可能在编译着色器时崩溃。LarpCity 提供独立的 AMD 版本。"
  },
  {
    "source": "{0}. VODKA is tuned and tested on NVIDIA only.",
    "translateParameters": [0],
    "target": "{0}。VODKA 仅针对 NVIDIA 优化和测试。"
  },
  {
    "source": "Version {0}.{1}.",
    "target": "版本 {0}.{1}。"
  },
  {
    "source": "{0} Older than {1}.{2}: update for DLSS 4 / Frame Generation and fewer driver resets.",
    "translateParameters": [0],
    "target": "{0}低于 {1}.{2}，请更新以支持 DLSS 4 / 帧生成并减少驱动重置。"
  },
  {
    "source": "Matches the recommendation for {0} GB: {1}.",
    "translateParameters": [1],
    "target": "已符合 {0} GB 显存的建议：{1}。"
  },
  {
    "source": "Recommended for {0} GB: {1}.",
    "translateParameters": [1],
    "target": "{0} GB 显存建议使用：{1}。"
  },
  {
    "source": "Missing: {0}. Re-copy your game dump.",
    "target": "缺少：{0}。请重新复制游戏文件。"
  },
  {
    "source": "Found {0} foreign file(s) in shader-replace (Victory / ReVictory shader pack detected via .shader-pack-version). Foreign shader packs use a different layout and cause missing pipelines / a black 3D world.",
    "target": "shader-replace 中发现 {0} 个外来文件（通过 .shader-pack-version 检测到 Victory / ReVictory 着色器包）。其他着色器包的结构不同，可能导致管线缺失或三维场景全黑。"
  },
  {
    "source": "Found {0} unrecognized file(s) in shader-replace ({1} foreign .dxil). Mixing shader packs from other forks (Victory, LarpCity, etc.) causes missing pipelines and a black 3D world.",
    "target": "shader-replace 中发现 {0} 个未知文件（含 {1} 个外来 .dxil）。混用 Victory、LarpCity 等分支的着色器包会导致管线缺失或三维场景全黑。"
  },
  {
    "source": "Found {0} unrecognized extra file(s) in shader-replace. Clean them so only VODKA's shipped shaders remain.",
    "target": "shader-replace 中发现 {0} 个未知额外文件。请清理并仅保留 VODKA 随附的着色器。"
  },
  {
    "source": "Clean ({0} VODKA shader files, no foreign shader packs).",
    "target": "文件正常（{0} 个 VODKA 着色器文件，无外来着色器包）。"
  },
  {
    "source": "{0} running: it can swap triggers and bumpers or send each button twice. Close it while playing (VODKA reads Xbox, PlayStation and most pads directly).",
    "target": "{0} 正在运行，可能交换扳机与肩键，或重复发送按键。游戏时请关闭；VODKA 可直接读取 Xbox、PlayStation 和多数手柄。"
  },
  {
    "source": "{0} running: its overlay can crash Frame Generation or cost frames. Close it if you have problems.",
    "target": "{0} 正在运行，其叠加显示可能导致帧生成崩溃或降低帧率。遇到问题时请关闭。"
  },
  {
    "source": "{0} GB RAM: 16 GB or more is needed; keep the pagefile System Managed and close other apps.",
    "target": "{0} GB 内存：需要至少 16 GB；请将分页文件设为系统管理，并关闭其他应用。"
  },
  {
    "source": "{0} GB RAM.",
    "target": "{0} GB 内存。"
  },
  {
    "source": "Only {0} GB free on the shader cache drive: keep at least 20 GB free.",
    "target": "着色器缓存所在磁盘仅剩 {0} GB，请保留至少 20 GB 可用空间。"
  },
  {
    "source": "{0} GB free on the shader cache drive.",
    "target": "着色器缓存所在磁盘剩余 {0} GB。"
  },
  {
    "source": "Removing foreign shader file {0}",
    "target": "移除外来着色器文件 {0}"
  },
  {
    "source": "Removed {0} foreign file(s) from shader-replace. Run Prepare Shaders once if needed.",
    "target": "已从 shader-replace 移除 {0} 个外来文件。必要时请运行一次“准备着色器”。"
  },
  {
    "source": "Nothing to apply for {0}",
    "target": "{0} 没有可应用的更改"
  },
  {
    "source": "No saves in {0}",
    "target": "{0} 中没有存档"
  },
  {
    "source": "Backing up {0}",
    "target": "备份 {0}"
  },
  {
    "source": " Your previous VODKA saves were kept in {0}.",
    "target": "之前的 VODKA 存档已保留在 {0}。"
  },
  {
    "source": "Imported {0} save files.{1}",
    "translateParameters": [1],
    "target": "已导入 {0} 个存档文件。{1}"
  },
  {
    "source": "Warning: found {0} foreign file(s) in shader-replace{1} — foreign shader packs can cause missing pipelines or a black 3D world. Open PC Setup -> Remove foreign shaders to clean it.",
    "target": "警告：shader-replace 中发现 {0} 个外来文件{1}，可能导致管线缺失或三维场景全黑。请在“电脑检查 → 移除外来着色器”中清理。"
  },
  {
    "source": "The configured shader-replace folder does not exist: {0}. Extract the full vodka-win64.zip archive or fix Shader Replacements in Settings -> Advanced.",
    "target": "配置的 shader-replace 文件夹不存在：{0}。请解压完整 vodka-win64.zip，或在“设置 → 高级”中修正着色器替换路径。"
  },
  {
    "source": "Missing 'shader-replace' folder next to vodka.exe ({0}). Extract the full vodka-win64.zip archive (including the shader-replace folder) into one folder, not just the .exe files.",
    "target": "vodka.exe（{0}）同目录下缺少 shader-replace 文件夹。请将完整 vodka-win64.zip（包括 shader-replace）解压到同一文件夹，不要只提取 exe 文件。"
  },
  {
    "source": "could not write {0}: {1}",
    "translateParameters": [1],
    "target": "无法写入 {0}：{1}"
  },
  {
    "source": "Reading process output: {0}",
    "translateParameters": [0],
    "target": "读取进程输出：{0}"
  },
  {
    "source": "Starting {0}",
    "translateParameters": [0],
    "target": "正在启动{0}"
  },
  {
    "source": "{0} finished",
    "translateParameters": [0],
    "target": "{0}已完成"
  },
  {
    "source": "{0} stopped on an internal VODKA error{1}: {2}. Update VODKA to the latest version; if it still happens, report it on GitHub with your logs (Console → Open Logs Folder).",
    "translateParameters": [0],
    "target": "{0}因 VODKA 内部错误{1}而停止：{2}。请更新 VODKA；若仍出现，请附日志在 GitHub 反馈（控制台 → 打开日志文件夹）。"
  },
  {
    "source": "{0} ended unexpectedly",
    "translateParameters": [0],
    "target": "{0}意外结束"
  },
  {
    "source": "{0} ended with exit code {1} ({2})",
    "translateParameters": [0],
    "target": "{0}已结束，退出码为 {1}（{2}）"
  },
  {
    "source": "{0} stopped on an error the game or a graphics component did not handle (0xE06D7363)",
    "translateParameters": [0],
    "target": "{0}因游戏或图形组件未处理的错误而停止（0xE06D7363）"
  },
  {
    "source": ": the game said \"{0}\"",
    "target": "：游戏报告“{0}”"
  }
]
