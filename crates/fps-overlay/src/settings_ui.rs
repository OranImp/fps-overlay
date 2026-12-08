//! The settings window: a sidebar of pages, each a card of rows with the label on the left and the
//! control on the right. Every change applies at once; closing the window keeps the app in the
//! tray.

use cpui::{Color, IconName, Options, Ui};
use fps_core::settings::{Anchor, Layout, OverlayFont, REFRESH_RATES, STATS_WINDOWS, TargetMode};
use fps_core::{AppSettings, FrameMetric, LowMethod};

use crate::app::{FpsApp, Readout, app_icon};
use crate::platform::{self, CaptureStatus};
use crate::{APP_NAME, VERSION, overlay, store};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Page {
    Target,
    Display,
    Position,
    Appearance,
    Behavior,
    About,
}

/// What the window remembers between frames, apart from the settings.
pub struct State {
    pub page: Page,
    hotkey_overlay: String,
    hotkey_click: String,
}

impl State {
    pub fn new(settings: &AppSettings) -> State {
        State {
            page: Page::Target,
            hotkey_overlay: settings.hotkey_toggle_overlay.clone(),
            hotkey_click: settings.hotkey_toggle_click_through.clone(),
        }
    }
}

pub fn options() -> Options {
    let mut options = Options::new(format!("{APP_NAME} 设置"))
        .size(860, 620)
        .min_size(720, 480);
    if let Some(icon) = app_icon() {
        options = options.icon(icon);
    }
    options
}

pub fn frame(app: &mut FpsApp, ui: &mut Ui<'_>) {
    let before = app.settings.clone();
    ui.row().fill().children(|ui| {
        sidebar(app, ui);
        ui.scroll()
            .fill()
            .px(32)
            .py(28)
            .gap(18)
            .children(|ui| match app.ui.page {
                Page::Target => target_page(app, ui),
                Page::Display => display_page(app, ui),
                Page::Position => position_page(app, ui),
                Page::Appearance => appearance_page(app, ui),
                Page::Behavior => behavior_page(app, ui),
                Page::About => about_page(app, ui),
            });
    });
    app.settings = std::mem::take(&mut app.settings).sanitized();
    if app.settings != before {
        // Let the app apply and save the change now rather than at the next tick.
        ui.waker().wake();
    }
}

fn sidebar(app: &mut FpsApp, ui: &mut Ui<'_>) {
    ui.column()
        .w(212)
        .h_fill()
        .p(12)
        .gap(2)
        .bg_muted()
        .children(|ui| {
            ui.row()
                .px(8)
                .pt(8)
                .pb(14)
                .gap(10)
                .items_center()
                .children(|ui| {
                    ui.icon(IconName::Monitor)
                        .size(22)
                        .text_color(Color::hex(crate::app::ACCENT));
                    ui.column().gap(0).children(|ui| {
                        ui.text(APP_NAME).font_bold();
                        ui.text(format_args!("帧率悬浮窗 · v{VERSION}"))
                            .text_sm()
                            .muted();
                    });
                });
            let page = &mut app.ui.page;
            ui.sidebar_label("悬浮窗");
            ui.sidebar_item(page, Page::Target, "目标窗口")
                .icon(IconName::Locate);
            ui.sidebar_item(page, Page::Display, "显示内容")
                .icon(IconName::Layers);
            ui.sidebar_item(page, Page::Position, "位置")
                .icon(IconName::Move);
            ui.sidebar_item(page, Page::Appearance, "外观")
                .icon(IconName::Palette);
            ui.sidebar_label("程序");
            ui.sidebar_item(page, Page::Behavior, "行为与统计")
                .icon(IconName::Settings);
            ui.sidebar_item(page, Page::About, "关于")
                .icon(IconName::Info);
            ui.spacer();
            status_chip(app, ui);
        });
}

fn status_chip(app: &FpsApp, ui: &mut Ui<'_>) {
    let (icon, color, text) = match &app.capture_status {
        CaptureStatus::Running => (IconName::Success, 0x22c55e, "帧数采集运行中".to_string()),
        CaptureStatus::Starting => (IconName::Loader, 0xf59e0b, "正在启动采集…".to_string()),
        CaptureStatus::NeedsAdmin => (IconName::Shield, 0xf59e0b, "需要管理员权限".to_string()),
        CaptureStatus::Failed(_) => (IconName::Warning, 0xef4444, "采集未运行".to_string()),
    };
    ui.row().px(8).py(8).gap(8).items_center().children(|ui| {
        ui.icon(icon).size(14).text_color(Color::hex(color));
        ui.text(text).text_sm().muted();
    });
}

fn page_header(ui: &mut Ui<'_>, title: &str, subtitle: &str) {
    ui.column().gap(4).pb(4).children(|ui| {
        ui.title(title);
        ui.text(subtitle).muted();
    });
}

/// A card titled `title` holding rows.
fn section(ui: &mut Ui<'_>, title: &str, body: impl FnOnce(&mut Ui<'_>)) {
    ui.column().w_fill().gap(8).children(|ui| {
        ui.text(title).text_sm().font_bold().muted();
        ui.card().gap(0).py(4).children(body);
    });
}

/// A row: label and description on the left, the control on the right.
fn row(ui: &mut Ui<'_>, title: &str, description: &str, control: impl FnOnce(&mut Ui<'_>)) {
    ui.row()
        .w_fill()
        .py(10)
        .gap(20)
        .items_center()
        .children(|ui| {
            ui.column().w_fill().gap(2).children(|ui| {
                ui.text(title);
                if !description.is_empty() {
                    ui.text(description).text_sm().muted();
                }
            });
            control(ui);
        });
}

fn live_preview(app: &FpsApp, ui: &mut Ui<'_>) {
    let readout = if app.target_active {
        app.readout
    } else {
        Readout {
            fps: Some(144.0),
            low1: Some(98.0),
            frame_ms: Some(6.9),
        }
    };
    ui.column().w_fill().gap(8).children(|ui| {
        ui.text("预览").text_sm().font_bold().muted();
        // A checkerboard-free dark stage, like a game scene, so the panel's transparency shows.
        ui.row()
            .w_fill()
            .h(140)
            .items_center()
            .justify_center()
            .rounded(12)
            .bg(Color::hex(0x334155))
            .children(|ui| overlay::panel(ui, &app.settings, &readout, false));
    });
}

// ---------------------------------------------------------------------------------------------
// Pages

fn target_page(app: &mut FpsApp, ui: &mut Ui<'_>) {
    page_header(ui, "目标窗口", "选择要显示帧率的游戏窗口。");

    let following = matches!(app.settings.target, TargetMode::Foreground);
    let mut mode = u8::from(!following);
    let mut switched = false;
    section(ui, "模式", |ui| {
        row(
            ui,
            "统计对象",
            "跟随前台：自动显示当前激活窗口的帧率；指定程序：只统计所选游戏。",
            |ui| {
                switched = ui.segmented(&mut mode).children(|group| {
                    group.item(0, "跟随前台窗口");
                    group.item(1, "指定程序");
                });
            },
        );
    });
    if switched || mode != u8::from(!following) {
        if mode == 0 {
            app.settings.target = TargetMode::Foreground;
        } else {
            // Start from the program in front of the list (or none, until one is picked).
            app.refresh_window_list();
            let exe = app
                .window_list
                .first()
                .map(|w| w.exe.clone())
                .unwrap_or_default();
            app.settings.target = TargetMode::Process { exe };
        }
    }
    if let TargetMode::Process { exe } = &app.settings.target {
        let current = exe.clone();
        let mut choices: Vec<(String, String)> = app
            .window_list
            .iter()
            .map(|w| {
                (
                    w.exe.clone(),
                    format!("{}  —  {}", w.exe, truncate(&w.title, 36)),
                )
            })
            .collect();
        if !current.is_empty()
            && !choices
                .iter()
                .any(|(exe, _)| exe.eq_ignore_ascii_case(&current))
        {
            choices.insert(0, (current.clone(), format!("{current}（未运行）")));
        }
        let mut selected = current.clone();
        let mut refresh = false;
        section(ui, "游戏", |ui| {
            row(
                ui,
                "游戏程序",
                "按程序名记忆，游戏重启后会自动重新找到。列表只含有可见窗口的程序。",
                |ui| {
                    ui.row().gap(8).items_center().children(|ui| {
                        if choices.is_empty() {
                            ui.text("没有找到可选窗口").muted();
                        } else {
                            ui.select(&mut selected, &choices).w(320);
                        }
                        refresh = ui.button("刷新").icon(IconName::Refresh).clicked();
                    });
                },
            );
        });
        if refresh {
            app.refresh_window_list();
            if current.is_empty()
                && let Some(first) = app.window_list.first()
            {
                selected = first.exe.clone();
            }
        }
        if selected != current && !selected.is_empty() {
            app.settings.target = TargetMode::Process { exe: selected };
        }
    }

    section(ui, "当前状态", |ui| {
        let (name, detail) = match &app.target {
            Some(t) => (
                t.exe.clone(),
                format!("{} · PID {}", truncate(&t.title, 48), t.pid),
            ),
            None => ("未找到目标".into(), "启动游戏并切换到它的窗口。".into()),
        };
        row(ui, &name, &detail, |ui| {
            let readout = app.readout;
            let text = match (app.target_active, readout.fps, readout.low1) {
                (true, Some(fps), low) => format!(
                    "{fps:.0} FPS · 1% Low {}",
                    low.map_or("--".into(), |l| format!("{l:.0}"))
                ),
                _ => "暂无帧数据".into(),
            };
            ui.text(text).font_bold();
        });
        ui.separator();
        let (title, detail) = match &app.capture_status {
            CaptureStatus::Running => (
                "帧数采集",
                "PresentMon 正在通过 ETW 读取帧时间（不注入游戏）。".to_string(),
            ),
            CaptureStatus::Starting => ("帧数采集", "正在启动 PresentMon…".to_string()),
            CaptureStatus::NeedsAdmin => (
                "需要管理员权限",
                "读取帧时间要用 Windows 事件跟踪（ETW），需要以管理员身份运行；\
                 或把当前用户加入“Performance Log Users”组并重新登录，之后无需管理员。"
                    .to_string(),
            ),
            CaptureStatus::Failed(why) => ("帧数采集失败", why.clone()),
        };
        let needs_admin =
            app.capture_status == CaptureStatus::NeedsAdmin && !platform::is_elevated();
        row(ui, title, &detail, |ui| {
            if needs_admin {
                let label = if app.restarting {
                    "等待确认…"
                } else {
                    "以管理员身份重启"
                };
                if ui
                    .button(label)
                    .primary()
                    .icon(IconName::Shield)
                    .disabled(app.restarting)
                    .clicked()
                {
                    app.restart_as_admin(ui.waker());
                }
            }
        });
        if let Some(error) = &app.restart_error {
            ui.text(error.as_str())
                .text_sm()
                .text_color(Color::hex(0xef4444));
        }
    });
}

fn display_page(app: &mut FpsApp, ui: &mut Ui<'_>) {
    page_header(ui, "显示内容", "选择悬浮窗显示的数值、排列方式和字体。");
    live_preview(app, ui);
    let s = &mut app.settings;
    section(ui, "数值", |ui| {
        row(ui, "FPS", "最近 1 秒的平均帧率。", |ui| {
            ui.switch(&mut s.show_fps, "");
        });
        ui.separator();
        row(
            ui,
            "1% Low",
            "统计窗口内最慢 1% 帧对应的帧率，反映卡顿。",
            |ui| {
                ui.switch(&mut s.show_low1, "");
            },
        );
        ui.separator();
        row(
            ui,
            "帧时间",
            "最近 1 秒的平均帧时间（毫秒）。",
            |ui| {
                ui.switch(&mut s.show_frametime, "");
            },
        );
        ui.separator();
        row(
            ui,
            "标签",
            "在数值旁显示 FPS / 1% LOW / MS。",
            |ui| {
                ui.switch(&mut s.show_labels, "");
            },
        );
    });
    section(ui, "排列与字体", |ui| {
        row(ui, "布局", "", |ui| {
            ui.segmented(&mut s.layout).children(|group| {
                group.item(Layout::Horizontal, "横排");
                group.item(Layout::Vertical, "竖排");
                group.item(Layout::Compact, "单行紧凑");
            });
        });
        ui.separator();
        let fonts: Vec<(OverlayFont, &str)> =
            OverlayFont::ALL.iter().map(|&f| (f, f.name())).collect();
        row(
            ui,
            "字体",
            "内置免费字体，数字等宽不跳动。",
            |ui| {
                ui.select(&mut s.font, &fonts).w(200);
            },
        );
        ui.separator();
        row(ui, "字号", "数值的大小（逻辑像素）。", |ui| {
            ui.row().gap(12).items_center().children(|ui| {
                ui.slider(&mut s.font_size, 12..=56).w(200);
                ui.text(format_args!("{} px", s.font_size)).w(48).muted();
            });
        });
    });
}

fn position_page(app: &mut FpsApp, ui: &mut Ui<'_>) {
    page_header(
        ui,
        "位置",
        "悬浮窗可以贴在游戏窗口的某个角上并随之移动，也可以固定在屏幕上。关闭鼠标穿透后可直接拖动悬浮窗，位置会被记住。",
    );
    let s = &mut app.settings;
    let anchors = [
        (Anchor::TargetTopLeft, "游戏窗口 · 左上角"),
        (Anchor::TargetTopRight, "游戏窗口 · 右上角"),
        (Anchor::TargetBottomLeft, "游戏窗口 · 左下角"),
        (Anchor::TargetBottomRight, "游戏窗口 · 右下角"),
        (Anchor::Free, "屏幕上的固定位置"),
    ];
    section(ui, "锚点", |ui| {
        row(ui, "停靠位置", "", |ui| {
            ui.select(&mut s.anchor, &anchors).w(220);
        });
        if s.anchor.follows_target() {
            ui.separator();
            row(
                ui,
                "水平偏移",
                "距所选角的水平距离（像素）。",
                |ui| {
                    ui.number_input(&mut s.offset_x, -2000..=2000).w(120);
                },
            );
            ui.separator();
            row(
                ui,
                "垂直偏移",
                "距所选角的垂直距离（像素）。",
                |ui| {
                    ui.number_input(&mut s.offset_y, -2000..=2000).w(120);
                },
            );
        } else {
            ui.separator();
            row(
                ui,
                "重置位置",
                "把悬浮窗移回屏幕左上角。",
                |ui| {
                    if ui.button("重置").clicked() {
                        s.free_position = None;
                    }
                },
            );
        }
    });
    section(ui, "交互", |ui| {
        row(
            ui,
            "鼠标穿透",
            "开启后点击会穿过悬浮窗落到游戏上；关闭后可拖动悬浮窗。",
            |ui| {
                ui.switch(&mut s.click_through, "");
            },
        );
        ui.separator();
        row(
            ui,
            "始终置顶",
            "保持在其他窗口（包括无边框全屏游戏）之上。",
            |ui| {
                ui.switch(&mut s.always_on_top, "");
            },
        );
    });
}

fn appearance_page(app: &mut FpsApp, ui: &mut Ui<'_>) {
    page_header(ui, "外观", "调整悬浮窗的颜色、透明度和形状。");
    live_preview(app, ui);
    let s = &mut app.settings;
    section(ui, "不透明度", |ui| {
        row(
            ui,
            "背景不透明度",
            "只影响数字后面的底板。",
            |ui| {
                percent_slider(ui, &mut s.bg_opacity, 0);
            },
        );
        ui.separator();
        row(
            ui,
            "整体不透明度",
            "数字和底板一起变淡。",
            |ui| {
                percent_slider(ui, &mut s.opacity, 10);
            },
        );
    });
    section(ui, "颜色", |ui| {
        row(ui, "背景颜色", "", |ui| {
            color_field(ui, &mut s.bg_color)
        });
        ui.separator();
        row(ui, "文字颜色", "", |ui| {
            color_field(ui, &mut s.text_color)
        });
        ui.separator();
        row(
            ui,
            "按帧率着色",
            "高于“流畅”显示绿色，低于“可玩”显示红色，之间为黄色。",
            |ui| {
                ui.switch(&mut s.color_by_fps, "");
            },
        );
        if s.color_by_fps {
            ui.separator();
            row(ui, "流畅（≥）", "", |ui| {
                ui.number_input(&mut s.good_fps, 1..=1000).w(120);
            });
            ui.separator();
            row(ui, "可玩（≥）", "", |ui| {
                ui.number_input(&mut s.ok_fps, 1..=1000).w(120);
            });
        }
    });
    section(ui, "形状", |ui| {
        row(ui, "圆角", "", |ui| {
            ui.row().gap(12).items_center().children(|ui| {
                ui.slider(&mut s.corner_radius, 0..=24).w(200);
                ui.text(format_args!("{} px", s.corner_radius))
                    .w(48)
                    .muted();
            });
        });
        ui.separator();
        row(ui, "内边距", "", |ui| {
            ui.row().gap(12).items_center().children(|ui| {
                ui.slider(&mut s.padding, 2..=24).w(200);
                ui.text(format_args!("{} px", s.padding)).w(48).muted();
            });
        });
        ui.separator();
        row(
            ui,
            "恢复默认外观",
            "颜色、透明度、字体和形状恢复为默认值。",
            |ui| {
                if ui.button("恢复默认").clicked() {
                    let d = AppSettings::default();
                    s.bg_opacity = d.bg_opacity;
                    s.opacity = d.opacity;
                    s.bg_color = d.bg_color;
                    s.text_color = d.text_color;
                    s.color_by_fps = d.color_by_fps;
                    s.corner_radius = d.corner_radius;
                    s.padding = d.padding;
                    s.font = d.font;
                    s.font_size = d.font_size;
                }
            },
        );
    });
}

fn behavior_page(app: &mut FpsApp, ui: &mut Ui<'_>) {
    page_header(ui, "行为与统计", "控制悬浮窗何时出现，以及数值如何计算。");
    let hotkey_error = app.hotkey_error.clone();
    let state = &mut app.ui;
    let s = &mut app.settings;
    section(ui, "显示", |ui| {
        row(
            ui,
            "显示悬浮窗",
            "也可以在托盘菜单或用快捷键切换。",
            |ui| {
                ui.switch(&mut s.overlay_visible, "");
            },
        );
        ui.separator();
        row(
            ui,
            "仅在游戏位于前台时显示",
            "切到其他窗口时自动隐藏（打开本设置窗口时仍会预览）。",
            |ui| {
                ui.switch(&mut s.only_when_foreground, "");
            },
        );
    });
    section(ui, "统计", |ui| {
        let windows: Vec<(u32, String)> = STATS_WINDOWS
            .iter()
            .map(|&w| (w, format!("最近 {w} 秒")))
            .collect();
        row(
            ui,
            "1% Low 统计窗口",
            "在多长时间内寻找最慢的 1% 帧。",
            |ui| {
                ui.select(&mut s.stats_window_secs, &windows).w(160);
            },
        );
        ui.separator();
        let methods = [
            (LowMethod::AverageWorst, "最慢 1% 帧的平均（推荐）"),
            (LowMethod::Percentile, "第 99 百分位帧时间（P99）"),
        ];
        row(
            ui,
            "1% Low 算法",
            "平均值对偶发卡顿更敏感；P99 是常见的百分位写法，数值通常略高。",
            |ui| {
                ui.select(&mut s.low_method, &methods).w(240);
            },
        );
        ui.separator();
        let metrics = [
            (FrameMetric::Presents, "游戏输出帧率（推荐）"),
            (FrameMetric::Displayed, "屏幕实际显示帧率"),
        ];
        row(
            ui,
            "帧率口径",
            "输出帧率与多数帧数工具一致；显示帧率会排除未上屏的帧。",
            |ui| {
                ui.select(&mut s.frame_metric, &metrics).w(240);
            },
        );
        ui.separator();
        let rates: Vec<(u32, String)> = REFRESH_RATES
            .iter()
            .map(|&r| (r, format!("{r} 毫秒")))
            .collect();
        row(
            ui,
            "刷新间隔",
            "悬浮窗数字的更新频率。",
            |ui| {
                ui.select(&mut s.refresh_ms, &rates).w(160);
            },
        );
    });
    section(ui, "快捷键", |ui| {
        row(ui, "启用全局快捷键", "", |ui| {
            ui.switch(&mut s.hotkeys_enabled, "");
        });
        ui.separator();
        hotkey_row(
            ui,
            "显示 / 隐藏悬浮窗",
            &mut state.hotkey_overlay,
            &mut s.hotkey_toggle_overlay,
        );
        ui.separator();
        hotkey_row(
            ui,
            "切换鼠标穿透",
            &mut state.hotkey_click,
            &mut s.hotkey_toggle_click_through,
        );
        if let Some(error) = hotkey_error {
            ui.separator();
            row(ui, "快捷键注册失败", &error, |_| {});
        }
    });
}

fn hotkey_row(ui: &mut Ui<'_>, title: &str, buffer: &mut String, setting: &mut String) {
    let valid = platform::hotkey_is_valid(buffer);
    let description = if valid {
        "格式如 Ctrl+Alt+F、Shift+F10"
    } else {
        "无法识别，请使用如 Ctrl+Alt+F 的格式"
    };
    row(ui, title, description, |ui| {
        ui.text_input(buffer).placeholder("Ctrl+Alt+F").w(180);
    });
    if valid && *buffer != *setting {
        *setting = buffer.trim().to_string();
    }
}

fn about_page(app: &mut FpsApp, ui: &mut Ui<'_>) {
    page_header(ui, "关于", "");
    section(ui, APP_NAME, |ui| {
        row(ui, "版本", "", |ui| {
            ui.text(VERSION).muted();
        });
        ui.separator();
        row(
            ui,
            "后台运行",
            "关闭设置窗口后程序仍在任务栏通知区域（^）运行，右键图标可退出。",
            |_| {},
        );
        ui.separator();
        row(ui, "设置文件", "所有设置自动保存。", |ui| {
            if ui.button("打开文件夹").icon(IconName::FolderOpen).clicked() {
                let dir = store::config_dir();
                let _ = std::fs::create_dir_all(&dir);
                platform::open_folder(&dir);
            }
        });
        ui.separator();
        row(
            ui,
            "退出程序",
            "关闭悬浮窗和后台采集。",
            |ui| {
                if ui.button("退出").danger().icon(IconName::Power).clicked() {
                    app.request_quit();
                    ui.waker().wake();
                }
            },
        );
    });
    section(ui, "致谢与许可", |ui| {
        row(ui, "界面框架", "cpui（Apache-2.0）", |_| {});
        ui.separator();
        row(
            ui,
            "帧数采集",
            "Intel PresentMon（MIT），基于 Windows 事件跟踪（ETW），不注入游戏进程。",
            |_| {},
        );
        ui.separator();
        row(
            ui,
            "字体",
            "JetBrains Mono、Inter、Rajdhani，以及由 Orbitron 修改而来的 FO Orbital（均为 SIL Open Font License 1.1）",
            |_| {},
        );
    });
}

// ---------------------------------------------------------------------------------------------
// Controls

fn percent_slider(ui: &mut Ui<'_>, value: &mut u32, min: u32) {
    ui.row().gap(12).items_center().children(|ui| {
        ui.slider(value, min..=100).w(200);
        ui.text(format_args!("{value}%")).w(48).muted();
    });
}

fn to_color(rgb: u32) -> Color {
    Color::hex(rgb)
}

fn from_color(color: Color) -> u32 {
    let channel = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u32;
    (channel(color.r) << 16) | (channel(color.g) << 8) | channel(color.b)
}

fn color_field(ui: &mut Ui<'_>, rgb: &mut u32) {
    let mut color = to_color(*rgb);
    let presets = [
        Color::hex(0x0b0d12),
        Color::hex(0x1f2937),
        Color::hex(0xf5f7fa),
        Color::hex(0x14b8a6),
        Color::hex(0x3b82f6),
        Color::hex(0xa855f7),
        Color::hex(0xf43f5e),
        Color::hex(0xfacc15),
    ];
    ui.color_picker(&mut color).presets(&presets);
    let picked = from_color(color);
    if picked != *rgb {
        *rgb = picked;
    }
}

fn truncate(text: &str, max: usize) -> String {
    if text.chars().count() <= max {
        text.to_string()
    } else {
        let mut cut: String = text.chars().take(max.saturating_sub(1)).collect();
        cut.push('…');
        cut
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colors_round_trip() {
        for rgb in [0x000000, 0xffffff, 0x14b8a6, 0x0b0d12] {
            assert_eq!(from_color(to_color(rgb)), rgb);
        }
    }

    #[test]
    fn truncates_by_characters() {
        assert_eq!(truncate("短标题", 10), "短标题");
        assert_eq!(truncate("一二三四五六", 4), "一二三…");
    }
}
