# ActiveScreen

[中文](#中文) | [English](#english)

让 Windows 11 的每一块显示器都像独立屏幕一样工作。 · Make each monitor on Windows 11 behave like its own screen.

> Rust 版（v1.15.0）：由原 C# 单文件实现移植而来，保持注册表键、互斥体名、注入标记、日志格式与外部集成契约完全兼容；托盘菜单为中文。
> Rust port (v1.15.0) of the original single-file C# app, keeping full compatibility with its registry keys, mutex name, injected-input marker, log format and external integrations; tray menu is in Chinese.

---

# 中文

## 简介

接上扩展显示器后，Windows 会把所有屏幕当作「一张大桌子」：按 `Win` 开始菜单总在主屏打开，`Alt+Tab` 和三指左右滑动也总在主屏弹出并列出全部窗口。ActiveScreen 用几个轻量组件解决这个问题，让每块屏幕都像一块独立屏幕：

- **ActiveScreen**：本仓库的托盘小程序（现为 Rust 实现），让 `Win` 在**鼠标光标所在的屏幕**打开开始菜单。
- **免费的 Windhawk 模组「Alt+Tab per monitor」**：把 Windows **自带**的 `Alt+Tab` 与三指左右滑动切换器搬到光标所在屏幕，只显示该屏窗口，保留原生外观与动画。
- **「Task view on cursor monitor」模组**（在本仓库 `windhawk/` 目录，供 Windhawk 使用）：让 Windows 自带的任务视图（三指上滑 / `Win`+`Tab`）在光标所在屏幕打开。
- **PowerToys FancyZones**（可选）：让新应用默认打开在光标所在屏幕。

其中 **ActiveScreen 本身是单个自包含程序**（Rust 编写，无 .NET、无第三方运行库或 DLL）：从 Release 下载 `ActiveScreen.exe` 双击即可运行，**不需要安装 Windhawk、PowerToys 或其他任何软件**。Windhawk 与 PowerToys 都是可选增强，不装时 `Win` 按屏打开与 ActiveScreen 自带的 `Alt+Tab` 切换器仍然工作。

当只连接 **1 块屏幕**时，ActiveScreen 会自动全部关闭（包括关闭由它启动的 Windhawk 与 PowerToys），Windows 恢复到与未安装时完全一致的行为。

| 操作 | Windows 原生 | 启用本方案后 |
| --- | --- | --- |
| `Win` | 开始菜单在主屏打开 | 开始菜单在**光标所在屏幕**打开 |
| `Alt`+`Tab` | 主屏显示，列出所有窗口 | **光标所在屏幕**显示，仅列出该屏窗口 |
| 三指左右滑动 | 主屏显示，列出所有窗口 | **光标所在屏幕**显示，仅列出该屏窗口 |
| 三指上滑 / `Win`+`Tab` | 任务视图在 Windows 选定的屏幕打开 | 任务视图在**光标所在屏幕**打开 |
| 打开新应用 | 主屏或上次位置 | 光标所在屏幕（PowerToys FancyZones） |
| 任务栏 | 所有任务栏显示所有应用 | 每个任务栏只显示自己屏幕上的应用 |
| **只接 1 块屏** | 原生 Windows | **完全原生 Windows**：ActiveScreen、模组、Windhawk、PowerToys 全部关闭 |

---

## 目录

1. [快速开始（约 5 分钟）](#快速开始约-5-分钟)
2. [每一步具体改了什么](#每一步具体改了什么)
3. [日常使用](#日常使用)
4. [拔掉与插回显示器](#拔掉与插回显示器)
5. [可选增强](#可选增强)
6. [常见问题排查](#常见问题排查)
7. [卸载](#卸载)
8. [工作原理](#工作原理)
9. [从源码构建与验证](#从源码构建与验证)
10. [要求与限制](#要求与限制)

---

## 快速开始（约 5 分钟）

_最短只需 30 秒：下载 `ActiveScreen.exe` 双击运行即可。下面其余步骤均为可选增强。_

### 第 1 步：运行 ActiveScreen（必需，约 30 秒）

1. 从本仓库 [最新 Release](https://github.com/ZhangSan-CN/active-screen/releases/latest) 下载 `ActiveScreen.exe`（约 450 KB）。
2. 直接双击运行即可。它是单个自包含程序（Rust 编写，无 .NET、无第三方运行库或 DLL），**不需要先运行安装脚本，也不需要安装其他软件**；连接 **2 块及以上屏幕**时托盘区会出现 ActiveScreen 图标，只接 1 块屏时自动静默。

> 程序未经代码签名，Windows SmartScreen 首次可能提示警告：选择「更多信息 → 仍要运行」，或自行[从源码构建](#从源码构建与验证)。

**可选（安装到用户目录并随 Windows 启动）**：若你克隆/下载了本仓库源码，可在仓库目录运行 `setup.ps1`。它会把 exe 复制到 `%LOCALAPPDATA%\ActiveScreen`、写入开机自启（`HKCU\...\Run`），并把任务栏设为「所有显示器显示任务栏、每个任务栏只显示本屏应用」（期间 Explorer 重启约 1 秒，属正常现象）；检测到已安装 Windhawk 时，还可选添加单屏自动关闭 Windhawk 模组的计划任务。**不运行 `setup.ps1` 也能正常使用**，只是程序留在下载目录、不开机自启、不改任务栏设置（可手动在 Windows 设置中调整）。开机自启也可稍后在托盘菜单勾选「随 Windows 启动」。

### 第 2 步（可选增强）：安装 Windhawk 与「Alt+Tab per monitor」模组

**这一步可以跳过**：不安装 Windhawk 时，`Win` 按屏打开照常工作，`Alt+Tab` 由 ActiveScreen 自带切换器接管（按光标所在屏幕过滤窗口，样式接近 Windows），托盘菜单也可开启按屏三指滑动；只是不使用 Windows 自带切换器的外观与动画，`Win`+`Tab`/三指上滑的任务视图也仍由 Windows 原生打开。

如果希望 `Alt+Tab` 与三指左右滑动使用 Windows **自带**的切换器并出现在光标所在屏幕，再按下面步骤安装（可选）：

1. 安装 [Windhawk](https://windhawk.net)（免费开源），或执行：

   ```powershell
   winget install --id RamenSoftware.Windhawk -e
   ```

2. 打开 Windhawk，点击右上角 **Explore（探索）**。
3. 搜索 **Alt+Tab per monitor**，点击同名模组（作者 L3r0y）的 **Details（详情）**。
4. 点击 **Install（安装）** → **Accept Risk and Install（接受风险并安装）**，等待几秒编译完成。
5. 保持默认设置：

   | 设置项 | 值 |
   | --- | --- |
   | Alt+Tab: Display location | Monitor where the cursor is |
   | Alt+Tab: Windows to show | Cursor's monitor only |

6. **推荐**：安装「Task view on cursor monitor」模组，让三指上滑 / `Win`+`Tab` 打开的光标屏任务视图。该模组不在 Windhawk 目录中，而在本仓库 [`windhawk/task-view-on-cursor-monitor.wh.cpp`](windhawk/task-view-on-cursor-monitor.wh.cpp)：打开该文件复制全部内容 → 在 Windhawk 点击 **Create a New Mod（新建模组）** → 全选示例代码（`Ctrl`+`A`）并粘贴 → **Compile Mod（编译模组）** → **Exit Editing Mode（退出编辑模式）**。它只改变任务视图显示的屏幕；单屏时不做任何事。
7. **仅当你使用了 `setup.ps1` 时**：再运行一次 `setup.ps1`（加 `-SkipTaskbar` 可避免重启任务栏）：

   ```powershell
   powershell -ExecutionPolicy Bypass -File .\setup.ps1 -SkipTaskbar
   ```

   检测到 Windhawk 后，会向 Windows 申请**一次**管理员权限（点击「是」）。这样拔到单屏时 ActiveScreen 可以关闭 Windhawk，插回双屏时再启动它（点「否」其他功能仍可用，只是单屏时 Windhawk 保持运行）。Windhawk 会随 Windows 自启；ActiveScreen 数秒内发现模组后便把 `Alt+Tab` 完全交给它。

   直接双击 exe 运行的用户无需此步：`Win` 与 `Alt+Tab` 功能不受影响，Windhawk 也照常工作；只是单屏时不会自动关闭 Windhawk 模组（ActiveScreen 自身仍会在单屏时停用钩子并隐藏托盘图标）。

### 第 3 步：确认触控板手势为 Windows 默认

设置 → 蓝牙和其他设备 → 触摸板 → **三指手势** → **滑动** 应为「切换应用并显示桌面」。若显示「自定义」，请改回「切换应用并显示桌面」。

### 第 4 步（推荐）：让任务栏像 Mac Dock 一样

设置 → 个性化 → 任务栏 → 任务栏行为 → 开启**自动隐藏任务栏**。这样每块屏幕的任务栏只在光标推到该屏底部时滑出。

### 第 5 步（推荐）：重新插拔时保留窗口位置

设置 → 系统 → 屏幕 → 多显示器设置 → 开启**记住窗口位置（基于显示器连接）**。

完成。最小配置只需第 1 步（下载并双击 `ActiveScreen.exe`）；第 2 步与 PowerToys 都是可选增强。把光标移到第二块屏幕，按 `Win`、`Alt`+`Tab` 或三指左右滑动试试。

---

## 每一步具体改了什么

> 以下设置只有在你主动运行 `setup.ps1` 或安装可选组件时才会生效；仅下载并双击 `ActiveScreen.exe` 不会修改任务栏、触控板或开机启动项，只会在首次运行时创建 `HKCU\Software\ActiveScreen` 保存自身设置并写日志（`%LOCALAPPDATA%\ActiveScreen\activescreen.log`）。

**`setup.ps1`**（可选；全部为当前用户级别，不修改系统级设置）：

| 变更 | 位置 |
| --- | --- |
| 每块显示器都显示任务栏 | `HKCU\...\Explorer\Advanced` `MMTaskbarEnabled = 1` |
| 每个任务栏只显示本屏窗口 | `HKCU\...\Explorer\Advanced` `MMTaskbarMode = 2` |
| 复制 `ActiveScreen.exe` 到 `%LOCALAPPDATA%\ActiveScreen` 并随 Windows 启动 | 文件 + `HKCU\...\Run\ActiveScreen` |
| 检查 PowerToys FancyZones 设置（只读） | `%LOCALAPPDATA%\Microsoft\PowerToys\FancyZones\settings.json` |

它**不会**修改触控板手势或显示设置。仅当安装了 Windhawk 且你在权限提示点击「是」时，`setup.ps1` 才会以管理员身份运行 `windhawk-tasks.ps1`，创建两个计划任务：`\ActiveScreen\Windhawk mods off` 与 `\ActiveScreen\Windhawk mods on`。它们执行固定命令，关闭/恢复 ActiveScreen 相关的 Windhawk 模组（*Alt+Tab per monitor*、*Task view on cursor monitor*、*Secondary Monitor Pin*），并在 `HKLM\SOFTWARE\ActiveScreen` 记录关闭了哪些模组。若没有其他自定义模组在运行，「关闭」任务还会完全退出 Windhawk（`windhawk.exe -exit`）并将服务设为 *Manual*，使单屏开机时不自启；「开启」任务负责重新拉起，卸载时恢复为 *Automatic*。若你使用了其他 Windhawk 模组，Windhawk 会继续为它们运行，不会被触碰。普通用户账户只能启动这些任务，不能修改它们。

`setup.ps1` 参数：`-SkipTaskbar` 保留任务栏设置；`-SkipSwipes` 跳过触控板相关；`-SkipWindhawk` 跳过计划任务；`-Uninstall` 完整卸载。

**ActiveScreen** 将自身设置保存在 `HKCU\Software\ActiveScreen`，并把简短日志写入 `%LOCALAPPDATA%\ActiveScreen\activescreen.log`（自动保持在 64 KB 以内）。

**Windhawk** 安装到 `C:\Program Files\Windhawk`，仅向 `explorer.exe` 注入模组。

---

## 日常使用

### 开始菜单

光标在任意屏幕按 `Win`，开始菜单在该屏打开；再按 `Win` 或 `Esc` 关闭。`Win`+`E`、`Win`+`R`、`Win`+`D` 等快捷键照常工作。

### Alt+Tab 与三指滑动

安装 Windhawk 模组后，两者都在光标所在屏幕显示 Windows 自带切换器，只列出该屏窗口并保留原生动画。需要所有屏幕的全部窗口时，`Win`+`Tab`（任务视图）仍显示全部，`Win`+`Alt`+`Tab` 在主屏显示 Windows 完整切换器（可在模组设置中调整）。

**未安装 Windhawk 模组时**，ActiveScreen 会自己接管 `Alt+Tab`，用与 Windows 相似风格的自带面板（实时预览、应用图标、标题），仅列出光标所在屏幕的窗口：按住 `Alt`，按 `Tab` / `Shift`+`Tab` 或方向键切换，松开 `Alt` 或按 `Enter` 确认，`Esc` 取消。此时三指滑动仍使用 Windows 原生行为（在主屏）。

### 在屏幕间移动窗口

`Win`+`Shift`+`←` / `→` 将当前窗口移到另一块屏幕。

### 托盘菜单

连接多屏时右键托盘图标，可开关各项功能、设置开机自启、打开系统设置或退出：

- Win 键在当前屏幕打开开始菜单
- Alt+Tab 只显示当前屏幕的窗口
- 三指滑动按屏幕切换（关闭 = 用 Windows 自带）
- 随 Windows 启动
- 触控板设置... / 任务栏设置... / 显示设置... / 项目主页 / 退出

---

## 拔掉与插回显示器

- **拔掉第二块屏幕**：ActiveScreen 在 1 秒内完全关闭——卸载键盘钩子与前台窗口钩子、隐藏托盘图标，Windows 就像没安装过它一样运行；若由它启动则关闭 PowerToys；通过计划任务关闭自有 Windhawk 模组，若无其他模组还在运行则关闭 Windhawk 本体（含托盘图标），让 Windows 原生 `Alt+Tab`、滑动与虚拟桌面不受影响（需要第 2 步的一次性授权）。若你使用了其他 Windhawk 模组，Windhawk 会继续为它们保持运行；你自己手动关闭过的模组不会被重新打开。
- **插回第二块屏幕**：数秒内全部自动恢复，包括 Windhawk、ActiveScreen 关闭过的模组以及 PowerToys（当 FancyZones 开启且 PowerToys 未运行时）。无需重启任何程序。单屏时 ActiveScreen 仅驻留后台、不安装任何钩子，只等待第二块屏幕出现。

---

## 可选增强

| 想要的效果 | 做法 |
| --- | --- |
| 新窗口打开在光标所在屏幕 | [PowerToys](https://aka.ms/installpowertoys) → FancyZones → 开启「将新创建的窗口移动到当前活动显示器」，关闭「将新创建的窗口移动到其上一个已知区域」。无需开启「开机自启」：ActiveScreen 在接入第二块屏幕时启动 PowerToys，回到单屏时再关闭（仅限由它启动的实例）。已打开的窗口保持原位。 |
| 不使用 Windhawk 时实现按屏三指滑动 | 托盘菜单 → 勾选「三指滑动按屏幕切换」。ActiveScreen 会在多屏时将三指左右滑动改为自带快捷键 `Win`+`Ctrl`+`Alt`+`←`/`→`，单屏、退出与注销时恢复 Windows 的「切换应用」。默认关闭；更推荐 Windhawk 模组，因为它保留 Windows 原生动画。 |
| 更流畅的笔记本屏幕 | 设置 → 系统 → 屏幕 → 高级显示器设置 → 选择更高刷新率。 |

### 切换虚拟桌面（四指滑动）

Windows 没有「每屏独立桌面」：切换桌面（四指左右滑动或 `Win`+`Ctrl`+`←`/`→`）总是所有屏幕一起切换，微软也未提供相关设置。最接近的方案：

- Windhawk → Explore → **Secondary Monitor Pin**（作者 tafadias）→ 安装。第二块屏幕上的窗口会显示在每个桌面上，因此切换桌面只改变主屏、副屏保持不变；把窗口移回主屏后它重新归属某个桌面。它利用 Windows 自带的「在所有桌面上显示此窗口」，保留原生滑动动画，关闭时会自动取消固定。ActiveScreen 在单屏时也会一并关闭它。
- 需要每屏完全独立的桌面，可使用替代 Windows 桌面的付费工具（如 [Actual Virtual Desktops](https://actualtools.com/virtualdesktops)）。ActiveScreen 不提供该功能。

---

## 常见问题排查

| 现象 | 解决办法 |
| --- | --- |
| 三指滑动无反应 | 设置 → 触摸板 → 三指手势 → **滑动** 必须是「切换应用并显示桌面」，不能是「自定义」或「无」 |
| 新应用打开在另一块屏 | 确认 PowerToys 正在运行（托盘图标）且 FancyZones 已开启；ActiveScreen 会在双屏时启动它，可查看日志中的 `PowerToys: started` |
| 上滑 / `Win`+`Tab` 在主屏打开任务视图 | 安装「Task view on cursor monitor」模组（见第 2.6 步） |
| 滑动或 `Alt+Tab` 仍出现在主屏 | 打开 Windhawk 检查 **Alt+Tab per monitor** 已安装且未禁用；刚安装请等待几秒 |
| `Win` 在主屏打开开始菜单 | 确认托盘图标存在（仅双屏显示）且「Win 键在当前屏幕打开开始菜单」已勾选；同时确认「在所有显示器上显示任务栏」已开启 |
| 副屏开始菜单偶尔需要按第二次 | 查看 `%LOCALAPPDATA%\ActiveScreen\activescreen.log`，每次按键都记录了发生的事情；欢迎带日志提 Issue |
| 管理员应用在前台时 `Win` / `Alt+Tab` 表现为原生 Windows | 预期行为：Windows 禁止其他应用向管理员窗口发送按键，ActiveScreen 主动让行以避免按键卡住 |
| 笔记本唤醒后副屏黑屏或待机 | 属于显示器或线缆连接问题，与 ActiveScreen 无关；重新插拔线缆/扩展坞或重启显示器。若变为复制模式，按 `Win`+`P` → **扩展** |
| SmartScreen 拦截 exe | 「更多信息 → 仍要运行」，或[从源码构建](#从源码构建与验证) |
| 检查 ActiveScreen 是否在运行 | 任务管理器 → 详细信息 → `ActiveScreen.exe`（单屏时没有托盘图标） |

---

## 卸载

1. **直接运行的 ActiveScreen.exe**：右键托盘图标 → **退出**，删除 `ActiveScreen.exe` 即可；如需清理自身设置与日志，可删除 `HKCU\Software\ActiveScreen` 和 `%LOCALAPPDATA%\ActiveScreen`。

2. **用 `setup.ps1` 安装的 ActiveScreen**：移除程序、自启动项与设置；若 ActiveScreen 修改过触控板滑动，则恢复 Windows 的「切换应用并显示桌面」：

   ```powershell
   powershell -ExecutionPolicy Bypass -File .\setup.ps1 -Uninstall
   ```

   安装阶段写入的任务栏设置会保留。如需撤销：设置 → 个性化 → 任务栏 → 任务栏行为 → 「在所有任务栏上显示应用」→ **所有任务栏**。若添加过 Windhawk 计划任务，Windows 会再次请求权限；被关闭过的模组会先恢复再删除任务。

3. **Windhawk 模组**（可选组件）：Windhawk → 对应模组 → **Remove（移除）**（或 **Disable（禁用）** 以保留安装）。要卸载 Windhawk 本体：设置 → 应用 → 安装的应用 → Windhawk → 卸载。

---

## 工作原理

- **Rust 实现、零第三方 crate**：整个托盘程序由 Rust 编写，Win32/COM/UIA 绑定以精简的原生 FFI 声明在 `crates/activescreen/src/platform/`，JSON/正则/时间格式化由内置小工具完成。无 .NET 运行时、无第三方依赖、无动态库，构建产物为单个 `dist\ActiveScreen.exe`（约 450 KB），行为与注册表契约与原 C# 版一致。
- **仅在多屏时工作**：启动及每次显示器变化时统计显示器数量；单屏时不安装任何钩子。
- **键盘钩子**：`WH_KEYBOARD_LL` 运行在独立高优先级线程，回调只更新状态并投递事件，不会拖慢输入；每 10 分钟及解锁后重挂，防止 Windows 在系统卡顿后静默摘除钩子。
- **在当前屏打开开始菜单**：光标在非主屏且独立按下 `Win` 时，先注入一个未使用的掩码键（`0xE8`）再抬起 `Win`，阻止 Windows 在主屏打开开始菜单；随后通过 UI Automation 找到该屏任务栏上的开始按钮并点击。若任务栏自动隐藏，会把光标停在屏幕边缘唤出后再还原。程序记住每个屏幕开始按钮的位置与布局指纹，任务栏刚开始滑入即可点击（约 0.1–0.15 秒）；窗口变化导致按钮可能移动时，下一次走一次谨慎路径（约 0.3 秒）。它会校验开始菜单是否真的打开，失败则重试一次；开始菜单已打开时把 `Win` 交还 Windows 用于关闭。
- **Alt+Tab**：若 Windhawk 模组 `alt-tab-per-monitor` 已启用（`HKLM\SOFTWARE\Windhawk\Engine\Mods\alt-tab-per-monitor`），ActiveScreen 完全让出 `Alt+Tab`；否则拦截 `Tab` 并用 DWM 实时缩略图按最近使用顺序显示自带切换器。所有自注入输入都带 `0x41435453` 标记以区分真实按键。
- **让行策略**：前台窗口属于管理员进程时，以及任何不属于本程序的快捷键，均原样放行。
- **任务视图模组**：`windhawk/task-view-on-cursor-monitor.wh.cpp` Hook `twinui.pcshell.dll` 中的 `TaskViewHost::Show`，把光标所在显示器传给 Windows 自带的任务视图，其余外观、动画与虚拟桌面栏完全不变；单屏时直接透传。
- **PowerToys**：双屏且 FancyZones 已开启、PowerToys 未运行时启动它并记录「由本程序启动」；单屏时仅对自启动实例发送托盘退出命令。
- **单屏时关闭 Windhawk 模组**：Windhawk 模组列表位于 HKLM，普通权限无法写入。显示器变为单屏时，ActiveScreen 启动 `Windhawk mods off` 计划任务（`schtasks /run`），记录并禁用开启中的自有模组，必要时关闭 Windhawk 并将服务设为 Manual；恢复双屏时启动 `Windhawk mods on` 仅还原自己关闭过的部分。Windhawk 监听注册表变化并实时加载/卸载模组，无需重启。

---

## 从源码构建与验证

### 环境要求

- Windows 11 x64
- Rust stable（MSRV **1.85**，Edition 2024），通过 [rustup.rs](https://rustup.rs) 安装 `x86_64-pc-windows-msvc` 工具链
- Visual Studio Build Tools 2022 →「使用 C++ 的桌面开发」（MSVC v143 + Windows 11 SDK）
- **不需要 .NET SDK**

工具链与 MSVC 目标已在 `rust-toolchain.toml` 与 `.cargo/config.toml` 中锁定。

### 构建命令

```cmd
cargo fmt --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
build.cmd
```

`build.cmd` 执行 `cargo build --release --bin ActiveScreen`，并将产物复制到 `dist\ActiveScreen.exe`，供 `setup.ps1` 与 GitHub Actions 发布流程直接使用。

开发辅助：`ActiveScreen.exe --force-single-monitor` 或设置环境变量 `ACTIVESCREEN_FORCE_SINGLE_MONITOR=1`，可模拟只连接 1 块屏幕（无需拔线即可测试单屏静默逻辑）。

### 项目结构

```text
Cargo.toml                  workspace 清单（version 1.15.0 / edition 2024 / MSRV 1.85）
Cargo.lock                  已提交的依赖锁文件
rust-toolchain.toml         stable 工具链 + rustfmt + clippy
.cargo/config.toml          x86_64-pc-windows-msvc 目标
crates/
  activescreen-core/        纯逻辑，可在任意 OS 上单元测试
    keys.rs                 虚拟键常量、吞键表、提权缓存
    mru.rs                  MRU 排序与裁剪
    layout.rs               切换器布局、高亮/淡入淡出插值
    config.rs               设置项名称、触控板三态规则
    log_rotate.rs           64 KB 半量截断策略
  activescreen/             Windows 托盘可执行文件（bin 名：ActiveScreen）
    src/main.rs             单实例互斥体、PerMonitorV2 DPI、命令行参数
    src/app.rs              隐藏消息窗口、定时器、事件分发
    src/tray.rs             程序化绘制 32×32 图标与中文右键菜单
    src/settings.rs         HKCU 设置与 Run 键自启动
    src/logging.rs          %LOCALAPPDATA%\ActiveScreen\activescreen.log
    src/input.rs            WH_KEYBOARD_LL 线程、状态机、事件队列
    src/start_launcher.rs   UIA 开始按钮点击、快/慢路径、重试
    src/switcher/           Alt+Tab 面板：控制器、MRU、图标、UI、截图
    src/integrations/       Windhawk 计划任务、PowerToys、触控板滑动
    src/platform/           原生 Win32/COM/UIA/DWM FFI 与安全封装
build.cmd                   构建并复制到 dist\ActiveScreen.exe
```

### 依赖与 Dependi

当前 workspace **没有任何第三方 crate 依赖**：全部 Win32/COM/UIA 绑定都声明为 `crates/activescreen/src/platform/` 中的原生 `extern "system"` FFI，JSON/正则/时间格式化由内置小工具完成。因此 `Cargo.toml` 与 `Cargo.lock` 已可直接被 Dependi 读取，无需更新。日后引入 crate 时，请在 `[workspace.dependencies]` 中声明明确的 semver 版本并用 `workspace = true` 引用，不要使用 `*` 或 git 源。

### 安装脚本

`setup.ps1`、`windhawk-tasks.ps1` 与 `windhawk/task-view-on-cursor-monitor.wh.cpp` 沿用原项目实现、未作修改。它们消费 `build.cmd` 产出的 `dist\ActiveScreen.exe`；Rust 二进制完整保持其契约（计划任务名、HKLM 标记、安装路径）。安装参数见「每一步具体改了什么」。

---

## 要求与限制

- **安装与依赖**：单个 `ActiveScreen.exe`（约 450 KB），无 .NET / VC++ 运行库 / 第三方 DLL 依赖；Windows 11 x64 下载后直接双击即可运行，`setup.ps1`、Windhawk、PowerToys 均为可选。
- Windows 11 扩展多屏（测试环境 26H2，双屏，自动隐藏任务栏）。Windows 10 可能可用，但未测试。
- 仅独立 `Win` 键会被重定向；`Ctrl`+`Esc`、`Win`+`S` 与 Copilot 键仍在主屏打开。
- 当前台为管理员权限应用时，使用 Windows 原生开始菜单与 `Alt+Tab`。
- Windhawk 模组为第三方项目，Hook 了 Windows 内部结构，重大系统更新后可能暂时失效，需等待模组作者更新。此时禁用该模组，ActiveScreen 自带的按屏 `Alt+Tab` 会自动接管。

## 致谢与许可

- [Windhawk](https://windhawk.net)（Ramen Software）、[Alt+Tab per monitor](https://windhawk.net/mods/alt-tab-per-monitor)（L3r0y）、[Secondary Monitor Pin](https://windhawk.net/mods/secondary-monitor-pin)（tafadias）
- [Microsoft PowerToys](https://github.com/microsoft/PowerToys) FancyZones

本项目采用 [MIT](LICENSE) 许可。

---
---

# English

## Overview

With an extended display, Windows treats your monitors as one big desk: the Start menu always opens on the main screen, and `Alt+Tab` and three-finger swipes always show up on the main screen with windows from every monitor. ActiveScreen fixes this with a few small pieces so each monitor behaves like its own screen:

- **ActiveScreen**: a tiny tray app (this repo, now written in Rust) that makes `Win` open Start on the monitor your cursor is on.
- **The free Windhawk mod "Alt+Tab per monitor"**: it moves Windows' *own* `Alt+Tab` and three-finger swipe switcher, with the same look and animation, to the monitor your cursor is on, showing only that monitor's windows.
- **The "Task view on cursor monitor" mod** (in this repo, under `windhawk/`, for Windhawk): Windows' own Task view (three-finger swipe up, `Win`+`Tab`) opens on the monitor your cursor is on.
- **PowerToys FancyZones** (optional): new apps open on the monitor your cursor is on.

**ActiveScreen itself is a single self-contained exe** (written in Rust, no .NET, no third-party runtime or DLLs): download `ActiveScreen.exe` from the Release and double-click it — **no Windhawk, PowerToys or any other software has to be installed first**. Windhawk and PowerToys are optional enhancements; without them, per-screen `Win` and ActiveScreen's own `Alt+Tab` switcher still work.

When you unplug down to **one screen**, ActiveScreen switches all of this off (it closes Windhawk and PowerToys too, if it started them) and Windows works exactly as it did before.

| Action | Windows on its own | With this setup |
| --- | --- | --- |
| `Win` | Start opens on the main screen | Start opens on the screen your cursor is on |
| `Alt`+`Tab` | On the main screen, every window | On the screen your cursor is on, only its windows |
| Three-finger swipe left/right | On the main screen, every window | On the screen your cursor is on, only its windows |
| Three-finger swipe up / `Win`+`Tab` | Task view on a screen Windows picks | Task view on the screen your cursor is on |
| Opening a new app | On the main screen or where it last was | On the screen your cursor is on (PowerToys) |
| Taskbar | Every app on every taskbar | Each screen's taskbar shows only its own apps |
| **Only one screen connected** | Normal Windows | **Normal Windows, exactly as before.** ActiveScreen, the mods, Windhawk and PowerToys switch off |

---

## Contents

1. [Quick setup (about 5 minutes)](#quick-setup-about-5-minutes)
2. [What each step changes](#what-each-step-changes)
3. [Using it day to day](#using-it-day-to-day)
4. [Unplugging and plugging in a monitor](#unplugging-and-plugging-in-a-monitor)
5. [Optional extras](#optional-extras)
6. [Troubleshooting](#troubleshooting)
7. [Uninstall](#uninstall)
8. [How it works](#how-it-works)
9. [Build and verify from source](#build-and-verify-from-source)
10. [Requirements and limitations](#requirements-and-limitations)

---

## Quick setup (about 5 minutes)

_Shortest path: 30 seconds — download and double-click `ActiveScreen.exe`. The remaining steps are optional enhancements._

---

### Step 1: Run ActiveScreen (required, about 30 seconds)

1. Download `ActiveScreen.exe` (about 450 KB) from the [latest release](https://github.com/ZhangSan-CN/active-screen/releases/latest).
2. Double-click it. It is one self-contained program (written in Rust, no .NET, no third-party runtimes or DLLs) and **needs no installer and no other software**. With **two or more screens** connected a small ActiveScreen icon appears in the tray; with only one screen it stays quiet automatically.

> The exe isn't code-signed, so Windows SmartScreen may warn you the first time. Choose **More info → Run anyway**, or [build it yourself](#build-and-verify-from-source).

**Optional (install to your profile and start with Windows)**: if you cloned or downloaded the repo source, run `setup.ps1` from the repo folder. It copies the exe to `%LOCALAPPDATA%\ActiveScreen`, adds the autostart Run entry (`HKCU\...\Run`), and sets the taskbar to show on every display with each taskbar listing only its own screen's apps (Explorer restarts for about a second, which is expected). If Windhawk is installed, it can also add the scheduled tasks that switch Windhawk's mods off while only one screen is connected. **Running `setup.ps1` is not required** — without it the exe works from wherever you downloaded it, just without autostart or those taskbar tweaks (you can also enable "Start with Windows" later from the tray menu, or change the taskbar in Windows Settings).

### Step 2 (optional): Install Windhawk and the "Alt+Tab per monitor" mod

**You can skip this step**: without Windhawk, per-screen `Win` still works and `Alt+Tab` uses ActiveScreen's built-in switcher (only the cursor screen's windows, in a Windows-like panel), and the tray menu can enable per-screen three-finger swipes. What you miss is Windows' *own* switcher look/animation, and `Win`+`Tab` / three-finger up Task view stays Windows' native primary-screen behavior.

Install the Windhawk mods below only if you want Windows' **own** `Alt+Tab` and three-finger swipe switcher on the cursor's screen (and Task view there too):

1. Install [Windhawk](https://windhawk.net) (free, open source). Either download it from the website, or run:

   ```powershell
   winget install --id RamenSoftware.Windhawk -e
   ```

2. Open Windhawk and click **Explore** (top right).
3. Search for **Alt+Tab per monitor** and click **Details** on the mod with that name (by L3r0y).
4. Click **Install**, then **Accept Risk and Install**. It compiles for a few seconds.
5. Leave the mod's settings at their defaults:

   | Setting | Value |
   | --- | --- |
   | Alt+Tab: Display location | Monitor where the cursor is |
   | Alt+Tab: Windows to show | Cursor's monitor only |

6. **Recommended**: install the **Task view on cursor monitor** mod, so a three-finger swipe up (or `Win`+`Tab`) opens Windows' own Task view on the screen your cursor is on. It's in this repo, not in Windhawk's catalog: open [`windhawk/task-view-on-cursor-monitor.wh.cpp`](windhawk/task-view-on-cursor-monitor.wh.cpp), copy all of it, then in Windhawk click **Create a New Mod**, select all the sample code (`Ctrl`+`A`), paste, click **Compile Mod**, then **Exit Editing Mode**. It only changes which screen Task view opens on; with one screen it does nothing.
7. **Only if you used `setup.ps1`**: run `setup.ps1` once more (add `-SkipTaskbar` so the taskbar doesn't restart):

   ```powershell
   powershell -ExecutionPolicy Bypass -File .\setup.ps1 -SkipTaskbar
   ```

   It sees Windhawk and asks Windows for permission **once** (click **Yes**). This lets ActiveScreen close Windhawk when you unplug down to one screen and start it again when you plug in ([details](#unplugging-and-plugging-in-a-monitor)). Click *No* and everything else still works; Windhawk just stays running with one screen. Windhawk starts with Windows by itself. ActiveScreen notices the mod within a few seconds and leaves `Alt+Tab` to it.

   If you run `ActiveScreen.exe` directly without `setup.ps1`, skip this point: `Win` and `Alt+Tab` work the same and Windhawk runs as usual; the only difference is that with one screen Windhawk's mods are not switched off automatically (ActiveScreen itself still removes its hooks and hides its tray icon on one screen).

### Step 3: Check your touchpad gestures are Windows' default

Settings → Bluetooth & devices → Touchpad → **Three-finger gestures** → **Swipes** should be **Switch apps and show desktop**. If it says *Custom*, pick *Switch apps and show desktop*.

### Step 4 (recommended): Make the taskbar feel like the Mac Dock

Settings → Personalization → Taskbar → Taskbar behaviors → turn on **Automatically hide the taskbar**. Each screen's taskbar then slides up only when you push the cursor to the bottom of *that* screen.

### Step 5 (recommended): Keep windows on their screen when you re-plug

Settings → System → Display → Multiple displays → turn on **Remember window locations based on monitor connection**.

That's it. The minimum setup is just Step 1 (download and run `ActiveScreen.exe`); Step 2 and PowerToys are optional extras. Try it: move the cursor to your second screen and press `Win`, `Alt`+`Tab`, or swipe left/right with three fingers.

---

## What each step changes

> None of the changes below happen unless you run `setup.ps1` yourself or install optional components. Just downloading and running `ActiveScreen.exe` does not touch the taskbar, touchpad or startup entries; it only creates `HKCU\Software\ActiveScreen` for its own settings and writes `%LOCALAPPDATA%\ActiveScreen\activescreen.log`.

**`setup.ps1`** (optional; all per user, nothing system-wide):

| Change | Where |
| --- | --- |
| Show a taskbar on every display | `HKCU\...\Explorer\Advanced` `MMTaskbarEnabled = 1` |
| Each taskbar shows only the apps on its own screen | `HKCU\...\Explorer\Advanced` `MMTaskbarMode = 2` |
| Copy ActiveScreen to `%LOCALAPPDATA%\ActiveScreen` and start it | files + `HKCU\...\Run\ActiveScreen` |
| Check PowerToys FancyZones settings, if installed | read only |

It does **not** change touchpad gestures or display settings. Only if Windhawk is installed, and only after you click **Yes** on the permission prompt, setup runs `windhawk-tasks.ps1` as administrator. It adds two scheduled tasks, `\ActiveScreen\Windhawk mods off` and `\ActiveScreen\Windhawk mods on`. They run fixed commands that turn ActiveScreen's Windhawk mods (*Alt+Tab per monitor*, *Task view on cursor monitor*, *Secondary Monitor Pin*) off or back on, and note which ones they turned off in `HKLM\SOFTWARE\ActiveScreen`. If no other Windhawk mod of yours is on, the "off" task also closes Windhawk completely (`windhawk.exe -exit`) and sets its service to *Manual*, so it doesn't start with Windows while only one screen is connected. The "on" task starts it again (on plug-in, and at sign-in when two screens are connected). Uninstall sets the service back to *Automatic*. If you use other Windhawk mods, Windhawk keeps running for them and they are never touched. Your account may only start these tasks, not change them.

Options: `-SkipTaskbar` leaves the taskbar settings alone, `-SkipSwipes` skips touchpad changes, `-SkipWindhawk` skips the Windhawk tasks, `-Uninstall` removes everything (see [Uninstall](#uninstall)).

**ActiveScreen** stores its own settings in `HKCU\Software\ActiveScreen` and writes a short log to `%LOCALAPPDATA%\ActiveScreen\activescreen.log` (kept under 64 KB).

**Windhawk** installs to `C:\Program Files\Windhawk` and loads this mod into `explorer.exe` only.

---

## Using it day to day

### Start menu

Press `Win` with the cursor on any screen: Start opens on that screen. Press `Win` again (or `Esc`) to close it. Shortcuts such as `Win`+`E`, `Win`+`R` and `Win`+`D` work as usual.

### Alt+Tab and three-finger swipe

With the Windhawk mod installed, both open Windows' own switcher on the screen your cursor is on, listing only that screen's windows, with Windows' own animation. Need every window from every screen? `Win`+`Tab` (Task view) still shows all of them, and `Win`+`Alt`+`Tab` shows Windows' full switcher on the main screen (configurable in the mod's settings).

**Without the Windhawk mod**, ActiveScreen handles `Alt`+`Tab` itself with its own switcher in the same style (live previews, icons, titles), limited to the cursor's screen: hold `Alt`, press `Tab` / `Shift`+`Tab` or the arrow keys, release `Alt` or press `Enter` to switch, `Esc` to cancel. The swipe then stays Windows' own, on the main screen.

### Moving windows between screens

`Win`+`Shift`+`←`/`→` moves the active window to the other screen.

### Tray menu

Right-click the ActiveScreen tray icon to toggle each feature on or off, toggle **Start with Windows**, open the touchpad, taskbar and display settings, or exit. The menu is in Chinese in this build:

- Win 键在当前屏幕打开开始菜单 (*Win key opens Start on this screen*)
- Alt+Tab 只显示当前屏幕的窗口 (*Alt+Tab shows only this screen's windows*)
- 三指滑动按屏幕切换（关闭 = 用 Windows 自带）(*Per-screen touchpad swipes*)
- 随 Windows 启动 (*Start with Windows*)
- 触控板设置... / 任务栏设置... / 显示设置... / 项目主页 / 退出 (*Touchpad / Taskbar / Display settings, Project page, Exit*)

---

## Unplugging and plugging in a monitor

- **Unplug your second screen**: ActiveScreen switches itself off within a second. It removes its keyboard and window hooks and hides its tray icon, so Windows works exactly as if it weren't installed. It closes PowerToys if it started it, turns its Windhawk mods off and closes Windhawk itself, tray icon included, so Windows' own Alt+Tab, swipes and desktops run without it (needs the one-time permission from Step 2). If you use other Windhawk mods, Windhawk stays open for them. A mod you had turned off yourself stays off.
- **Plug it back in**: everything comes back on its own within a few seconds, including Windhawk, the mods ActiveScreen turned off, and PowerToys (if FancyZones is on and PowerToys isn't already running). Nothing to restart. With one screen ActiveScreen stays in the background using no hooks, only waiting for a second screen.

---

## Optional extras

| What you want | How |
| --- | --- |
| New apps open on the screen your cursor is on | [PowerToys](https://aka.ms/installpowertoys) → FancyZones → *Move newly created windows to the current active monitor* **on**, and *Move newly created windows to their last known zone* **off**. You don't need *Run at startup*: ActiveScreen starts PowerToys when a second screen is connected and closes it again with one screen (only if ActiveScreen was the one that started it). Windows that are already open stay on their own screen |
| Per-screen swipes without Windhawk | Tray menu → **Per-screen touchpad swipes**. ActiveScreen then sets three-finger swipe left/right to its own shortcut (`Win`+`Ctrl`+`Alt`+`←`/`→`) while two or more screens are connected, and puts Windows' *Switch apps* back with one screen, on exit and at sign-out. Off by default; the Windhawk mod is the better choice because it keeps Windows' own animation |
| Smoother laptop screen | Settings → System → Display → Advanced display → choose a higher refresh rate if your screen supports it |

### Switching desktops (four-finger swipe)

Windows has no separate desktops per screen: switching desktops (four-finger swipe left/right, or `Win`+`Ctrl`+`←`/`→`) always switches every screen together, and Microsoft offers no setting for it. The closest you can get without replacing Windows' desktops:

- Windhawk → Explore → **Secondary Monitor Pin** (by tafadias) → Install. Windows on your second screen are then shown on every desktop, so a desktop switch changes only the main screen and the second screen stays as it is. Move a window back to the main screen and it belongs to one desktop again. It uses Windows' own *Show this window on all desktops*, keeps Windows' own swipe animation, and unpins its windows when it is turned off. ActiveScreen turns it off with one screen like the other mod.
- Fully separate desktops on each screen need a tool that replaces Windows' desktops, such as [Actual Virtual Desktops](https://actualtools.com/virtualdesktops) (paid). ActiveScreen doesn't do that.

---

## Troubleshooting

| Problem | Fix |
| --- | --- |
| Three-finger swipe does nothing | Settings → Touchpad → Three-finger gestures → **Swipes** must be *Switch apps and show desktop*, not *Custom* or *Nothing* |
| New apps open on the other screen | PowerToys must be running (tray icon) with FancyZones on. ActiveScreen starts it with two screens; check the log for "PowerToys: started" |
| Swipe up / `Win`+`Tab` opens Task view on the main screen | Install the **Task view on cursor monitor** mod (Step 2.6) |
| Swipe or Alt+Tab still appears on the main screen | Open Windhawk and check that **Alt+Tab per monitor** is installed and not disabled. If you just installed it, wait a few seconds |
| `Win` opens Start on the main screen | Check the tray icon is there (it only shows with two or more screens) and **Win key opens Start on this screen** is ticked. Also make sure **Show my taskbar on all displays** is on (Settings → Personalization → Taskbar → Taskbar behaviors) |
| Start on the second screen sometimes needs a second press | Look at `%LOCALAPPDATA%\ActiveScreen\activescreen.log`: each press records what happened. Please open an issue with those lines |
| An admin app is in front and Win / Alt+Tab behave like normal Windows | Expected: Windows blocks other apps from sending keys to administrator windows, so ActiveScreen steps aside to avoid stuck keys |
| Second monitor goes black or into standby after the laptop wakes up | That's the monitor or cable link, not ActiveScreen. Unplug and re-plug the cable (or dock), or power-cycle the monitor. If it mirrors instead of extending, press `Win`+`P` → **Extend** |
| SmartScreen blocks the exe | **More info → Run anyway**, or [build it from source](#build-and-verify-from-source) |
| Check whether ActiveScreen is running | Task Manager → Details → `ActiveScreen.exe` (with one screen it has no tray icon) |

---

## Uninstall

1. **A directly run ActiveScreen.exe**: right-click the tray icon → **Exit**, then delete `ActiveScreen.exe`. Optionally remove its own settings with `HKCU\Software\ActiveScreen` and its log folder `%LOCALAPPDATA%\ActiveScreen`.

2. **ActiveScreen installed with `setup.ps1`**: removes the app, its autostart entry and its settings, and puts touchpad swipes back to Windows' *Switch apps and show desktop* if ActiveScreen had changed them:

   ```powershell
   powershell -ExecutionPolicy Bypass -File .\setup.ps1 -Uninstall
   ```

   The taskbar settings from setup are kept. To undo them: Settings → Personalization → Taskbar → Taskbar behaviors → *Show my taskbar apps on* → **All taskbars**. If the Windhawk tasks were added, Windows asks for permission once more to remove them; any mod they had turned off is turned back on first.

3. **The Windhawk mods** (optional component): Windhawk → the mod → **Remove** (or **Disable** to keep it installed but off). To remove Windhawk itself: Settings → Apps → Installed apps → Windhawk → Uninstall.

---

## How it works

- **Rust, zero third-party crates**: the tray app is written in Rust, with Win32/COM/UIA bindings declared as minimal raw `extern "system"` FFI in `crates/activescreen/src/platform/`, and small in-tree helpers for JSON/regex/time formatting. No .NET runtime, no third-party dependencies, no extra DLLs — a single `dist\ActiveScreen.exe` (~450 KB) that preserves the original C# behavior and compatibility contracts.
- **Only with two or more screens**: ActiveScreen counts monitors at start-up and on every display change. With one screen it installs no hooks at all.
- **Keyboard hook**: a low-level keyboard hook (`WH_KEYBOARD_LL`) runs on its own high-priority thread and only flips a few flags and posts events, so typing is never slowed. It's re-armed every 10 minutes and after unlocking, because Windows silently drops hooks after some system stalls.
- **Start on the current screen**: when `Win` is tapped on its own with the cursor on a non-main screen, an unused "mask" key (`0xE8`) is sent before the `Win` release so Windows doesn't open Start on the main screen. ActiveScreen then clicks the Start button on that screen's taskbar, found with UI Automation. If the taskbar is auto-hidden it holds the cursor on the screen edge so the taskbar slides in, then puts the cursor back. It checks that Start really opened and retries once if not. If Start is already open, the `Win` press is left to Windows so it closes. It remembers where each screen's Start button is and clicks as soon as the auto-hidden taskbar starts sliding in (about 0.1–0.15 s). After windows open or close on that screen the button may have moved, so the next press takes the careful path once (about 0.3 s).
- **Alt+Tab**: if the Windhawk mod is enabled (`HKLM\SOFTWARE\Windhawk\Engine\Mods\alt-tab-per-monitor`), ActiveScreen leaves Alt+Tab completely to Windows. Otherwise it keeps the `Tab` press from Windows and shows its own switcher with DWM live previews, ordered by recent use. All self-injected input carries a `0x41435453` marker so it can be distinguished from real key presses.
- **Steps aside** when the window in front belongs to an app running as administrator, and for any shortcut it doesn't own.
- **Task view mod**: `windhawk/task-view-on-cursor-monitor.wh.cpp` hooks `TaskViewHost::Show` in `twinui.pcshell.dll` (inside `explorer.exe`) and hands it the cursor's monitor instead of the one Windows picked. Task view itself is untouched. With one monitor it passes the call straight through.
- **PowerToys**: with two screens, if FancyZones is on and PowerToys isn't running, ActiveScreen starts it and remembers that it did. With one screen it closes it again through PowerToys' own tray *Exit* command, but only if it started it.
- **Windhawk mods with one screen**: Windhawk keeps its mod list under `HKLM`, which ActiveScreen can't write. On a change to one screen it starts the `Windhawk mods off` task (`schtasks /run`), which sets `Disabled = 1` on the mods that are on and notes them, then closes Windhawk if no other mod is on. With two screens it starts `Windhawk mods on`, which turns back on only those and starts Windhawk again if it was the one that closed it. Windhawk watches that key and loads or unloads mods live.

---

## Build and verify from source

### Prerequisites

- Windows 11 x64
- Rust stable (MSRV **1.85**, Edition 2024), installed via [rustup.rs](https://rustup.rs) with the `x86_64-pc-windows-msvc` toolchain
- Visual Studio Build Tools 2022 → **Desktop development with C++** (MSVC v143 + Windows 11 SDK)
- **No .NET SDK required**

The toolchain and MSVC target are pinned in `rust-toolchain.toml` and `.cargo/config.toml`.

### Commands

```cmd
cargo fmt --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
build.cmd
```

`build.cmd` runs `cargo build --release --bin ActiveScreen` and copies the result to `dist\ActiveScreen.exe`, which `setup.ps1` and the GitHub Actions release workflow consume directly.

Development aid: `ActiveScreen.exe --force-single-monitor` (or `ACTIVESCREEN_FORCE_SINGLE_MONITOR=1`) behaves as if only one monitor were connected, so you can test the single-screen behavior without unplugging a cable.

### Layout

```text
Cargo.toml                  workspace manifest (v1.15.0 / edition 2024 / MSRV 1.85)
Cargo.lock                  committed lockfile
rust-toolchain.toml         stable toolchain + rustfmt + clippy
.cargo/config.toml          x86_64-pc-windows-msvc target
crates/
  activescreen-core/        pure logic, unit-testable on any OS
    keys.rs                 VK constants, swallowed-key table, elevated cache
    mru.rs                  MRU ordering and pruning
    layout.rs               switcher layout, highlight/fade interpolation
    config.rs               settings names, touchpad three-state rules
    log_rotate.rs           64 KB half-truncation policy
  activescreen/             Windows tray executable (bin name: ActiveScreen)
    src/main.rs             single instance mutex, PerMonitorV2 DPI, args
    src/app.rs              hidden message window, timers, event dispatch
    src/tray.rs             drawn 32x32 tray icon and Chinese context menu
    src/settings.rs         HKCU settings + Run key autostart
    src/logging.rs          %LOCALAPPDATA%\ActiveScreen\activescreen.log
    src/input.rs            WH_KEYBOARD_LL thread, state machine, event queue
    src/start_launcher.rs   UIA StartButton click, fast/careful paths, retry
    src/switcher/           Alt+Tab panel: controller, MRU tracker, icons, UI, snapshots
    src/integrations/       Windhawk tasks, PowerToys, touchpad swipes
    src/platform/           raw Win32/COM/UIA/DWM FFI + small safe wrappers
build.cmd                   cargo build --release + copy to dist\ActiveScreen.exe
```

### Dependencies and Dependi

The workspace has **no third-party crate dependencies**: all Win32/COM/UIA bindings are declared as raw `extern "system"` FFI in `crates/activescreen/src/platform/`, and JSON/regex/time formatting are done with small in-tree helpers. `Cargo.toml` and `Cargo.lock` are therefore Dependi-ready as-is (nothing to update today). When crates are added later, declare explicit semver requirements under `[workspace.dependencies]` and reference them with `workspace = true`; do not use `*` or git sources.

### Installer scripts

`setup.ps1`, `windhawk-tasks.ps1` and `windhawk/task-view-on-cursor-monitor.wh.cpp` are the original installer/scheduled-task helpers and Windhawk mod, kept unchanged. They consume `dist\ActiveScreen.exe` produced by `build.cmd`; the Rust binary keeps their contracts (task names, HKLM markers, install path). See "What each step changes" for script options.

---

## Requirements and limitations

- **Install & dependencies**: a single `ActiveScreen.exe` (about 450 KB), no .NET / VC++ runtime / third-party DLL dependencies. On Windows 11 x64 just download and double-click it; `setup.ps1`, Windhawk and PowerToys are all optional.
- Windows 11 with an extended display (tested on 26H2, two monitors, auto-hidden taskbar). Windows 10 may work but isn't tested.
- Only the plain `Win` key is redirected. `Ctrl`+`Esc`, `Win`+`S` and the Copilot key still open on the main screen.
- While an app running as administrator is in front, Windows' own Start and Alt+Tab are used.
- The Windhawk mod is a third-party project. It hooks Windows internals, so a big Windows update can break it until its author updates it. If that happens, disable the mod and ActiveScreen's own per-screen Alt+Tab takes over automatically.

## Credits

- [Windhawk](https://windhawk.net) by Ramen Software, the [Alt+Tab per monitor](https://windhawk.net/mods/alt-tab-per-monitor) mod by L3r0y, and the [Secondary Monitor Pin](https://windhawk.net/mods/secondary-monitor-pin) mod by tafadias.
- [Microsoft PowerToys](https://github.com/microsoft/PowerToys) FancyZones.

Licensed under [MIT](LICENSE).
