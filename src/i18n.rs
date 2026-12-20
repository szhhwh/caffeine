use serde::{Deserialize, Serialize};
use std::{
    fmt::Display,
    sync::atomic::{AtomicBool, Ordering},
};
use windows_sys::Win32::{
    Globalization::GetUserDefaultUILanguage, System::SystemServices::LANG_CHINESE,
};

static CHINESE: AtomicBool = AtomicBool::new(false);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum Language {
    #[default]
    System,
    Chinese,
    English,
}

impl Language {
    fn resolve(self, windows_id: u16) -> Self {
        match self {
            Self::System if u32::from(windows_id) & 0x3ff == LANG_CHINESE => Self::Chinese,
            Self::System => Self::English,
            explicit => explicit,
        }
    }

    pub fn activate(self) {
        let language = self.resolve(unsafe { GetUserDefaultUILanguage() });
        CHINESE.store(language == Self::Chinese, Ordering::Relaxed);
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::System => system(),
            Self::Chinese => "简体中文",
            Self::English => "English",
        }
    }
}

pub(crate) fn locale() -> &'static str {
    if CHINESE.load(Ordering::Relaxed) {
        "zh-CN"
    } else {
        "en"
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) enum Builtin {
    Everyday,
    Reading,
    Presentation,
    Download,
}

impl Builtin {
    pub fn names(self) -> [&'static str; 2] {
        match self {
            Self::Everyday => ["日常使用", "Everyday"],
            Self::Reading => ["阅读", "Reading"],
            Self::Presentation => ["会议演示", "Presentation"],
            Self::Download => ["夜间下载", "Overnight download"],
        }
    }

    pub fn label(self) -> &'static str {
        self.names()[usize::from(!CHINESE.load(Ordering::Relaxed))]
    }
}

macro_rules! catalog {
    ($($name:ident => $zh:literal, $en:literal;)+) => {
        $(
            pub(crate) fn $name() -> &'static str {
                if CHINESE.load(Ordering::Relaxed) { $zh } else { $en }
            }
        )+
        #[cfg(test)]
        const MESSAGES: &[(&str, &str, &str)] = &[$((stringify!($name), $zh, $en)),+];
    };
}

macro_rules! templates {
    ($($name:ident($value:ident) => $zh:literal, $en:literal;)+) => {
        $(
            pub(crate) fn $name($value: impl Display) -> String {
                if CHINESE.load(Ordering::Relaxed) {
                    format!($zh, $value = $value)
                } else {
                    format!($en, $value = $value)
                }
            }
        )+
    };
}

catalog! {
    home_options => "首页与托盘", "Home and tray";
    home_scope => "跟随应用和自动化规则使用各自的合盖设置。", "Linked apps and rules use their own lid settings.";
    notify_scope => "只有首页、托盘和场景的计时结束时会通知。", "Only timers from Home, the tray, or a scene notify you when they end.";
    leave_editor => "放弃并前往", "Discard and go";
    order => "场景顺序", "Scene order";
    earlier => "向上移动", "Move up";
    later => "向下移动", "Move down";
    no_sessions => "当前没有运行中的任务", "No sessions running";
    off => "未开启", "Off";
    last_minute => "将在 1 分钟内结束", "Ends in less than a minute";
    end_awake => "结束唤醒", "End session";
    start_awake => "开启保持唤醒", "Keep awake";
    end_scene => "退出当前场景", "Exit current scene";
    pause => "暂停", "Pause";
    resume => "继续", "Resume";
    change_running => "应用后将从现在开始重新计时。", "Applying restarts the timer from now.";
    change_paused => "应用后会重置计时，仍保持暂停。", "Applying resets the timer and leaves it paused.";
    more => "更多", "More";
    back => "返回", "Back";
    keep_awake => "保持唤醒", "Keep awake";
    session_changed => "任务状态已变化，请核对后重试。", "Sessions changed. Review them and try again.";
    pause_awake => "应用后将暂停首页的定时任务，或结束不限时任务。", "This will pause a timed home session or end an unlimited one.";
    delete_rule => "删除这条规则？它正在运行的任务也会结束。", "Delete this rule and end any session it started?";
    link_app => "跟随应用", "Link an app";
    session_list => "运行中的任务", "Sessions";
    session_length => "时长", "Duration";
    screen_label => "屏幕", "Display";
    set_time => "自定义时长", "Custom duration";
    power_lid => "电源与合盖", "Power & lid";
    preferences => "偏好设置", "Preferences";
    quit_app => "退出 Caffeine", "Quit Caffeine";
    quit_help => "退出会保留定时任务进度，结束不限时任务、跟随应用和自动化任务，并恢复合盖设置。只想关闭窗口，请用右上角的关闭按钮。", "Quitting preserves progress for timed sessions, ends unlimited, linked-app, and automated sessions, and restores lid settings. To close only the window, use the close button in the top-right corner.";
    reduced => "减少动画", "Reduce motion";
    reduced_os => "Windows 已关闭动画效果", "Windows animations are disabled.";
    title => "Caffeine · 控制中心", "Caffeine · Control Center";
    home => "概览", "Overview";
    profiles => "场景", "Scenes";
    manage_profiles => "管理场景", "Manage scenes";
    default_plan => "常用设置", "My settings";
    custom_scene => "自定义", "Custom";
    no_scene => "无场景", "No scene";
    scene_help => "点击名称编辑，点击播放按钮启动。场景会临时应用时长、屏幕和合盖设置，结束后恢复常用设置。", "Select a name to edit or press play to start. Scenes apply duration, display and lid settings until the session ends.";
    scene_options => "场景选项", "Scene options";
    temporary_scene => "本次调整仅对当前任务生效。", "Changes apply only to the current session.";
    save_defaults => "调整将保存为常用设置，开关保持关闭。", "Saves your usual settings without turning on Keep awake.";
    rules => "自动化", "Automation";
    minimize => "最小化", "Minimize";
    close => "关闭控制中心", "Close control center";
    pending => "正在尝试恢复系统设置", "System restore pending";
    system => "跟随系统", "System";
    light => "浅色", "Light";
    dark => "深色", "Dark";
    appearance => "外观", "Appearance";
    language => "语言", "Language";
    startup_options => "启动与通知", "Startup and notifications";
    startup => "登录 Windows 后在托盘启动", "Start in the tray when I sign in to Windows";
    notify => "计时结束时通知我", "Notify me when the timer ends";
    shortcuts => "托盘操作", "Tray controls";
    tray_help => "左键开启或结束不限时任务，暂停或继续定时任务。中键续杯 15 分钟，右键查看更多操作。", "Left-click to start or end unlimited sessions, or pause and resume timed sessions. Middle-click adds 15 minutes. Right-click shows more options.";
    close_help => "关闭窗口后 Caffeine 会继续在托盘运行。如需彻底退出，请从托盘菜单选择「退出」。", "Closing the window keeps Caffeine running in the tray. To quit completely, choose “Quit” from the tray menu.";
    open => "打开控制中心", "Open control center";
    autostart => "登录时启动", "Start at sign-in";
    quit => "退出", "Quit";
    idle => "Caffeine · 未激活", "Caffeine · Idle";
    finished => "计时已结束", "Timer ended";
    paused => "已暂停", "Paused";
    stop => "结束", "End";
    extend => "续杯 15 分钟", "Add 15 min";
    no_limit => "不限时", "Unlimited";
    scheduled => "定时运行", "Timer running";
    unlimited_active => "已开启 · 不限时", "On · No time limit";
    custom => "自定义…", "Custom…";
    screen => "保持屏幕常亮", "Keep the display on";
    lid => "阻止合盖睡眠", "Stay awake with the lid closed";
    behavior => "行为", "Behavior";
    timing_options => "时间设置", "Timing";
    ventilation => "合盖运行时请保持散热，放入包内前请先结束任务。", "Keep vents clear with the lid closed. End the session before putting your laptop in a bag.";
    countdown => "倒计时", "Countdown";
    until => "指定时间", "End at";
    unlimited_hint => "持续保持唤醒，直到结束任务或触发电源保护。", "Stay awake until the session ends or power protection intervenes.";
    duration => "持续时间", "Duration";
    minutes => "分钟", "minutes";
    end => "结束时刻", "End time";
    local => "本地时间", "Local time";
    fixed_hint => "使用 24 小时制。若今天的时刻已过，将在明天结束。暂停后截止时间不变。", "Use 24-hour time. A time that has passed means tomorrow. Pausing does not change the end time.";
    lid_warning => "运行时会临时修改合盖设置，请保持设备通风。", "This temporarily changes the lid setting. Keep the laptop ventilated.";
    start_binding => "开始跟随", "Link and start";
    replace => "切换并启动", "Switch and start";
    restart_scene => "重新开始", "Restart";
    duration_hint => "持续时间（分钟）", "Duration in minutes";
    end_hint => "结束时刻 HH:MM", "End time HH:MM";
    minute_error => "请填写有效的整数分钟数", "Enter a whole number of minutes.";
    display_on => "保持亮屏", "Display on";
    display_off => "允许熄屏", "Display may sleep";
    display_on_lid => "保持亮屏 · 阻止合盖睡眠", "Display on · Lid sleep blocked";
    display_off_lid => "允许熄屏 · 阻止合盖睡眠", "Display may sleep · Lid sleep blocked";
    profile_name => "场景名称", "Scene name";
    new_profile => "新建场景", "New scene";
    edit_profile => "编辑场景", "Edit scene";
    pin => "固定到托盘菜单", "Pin to tray menu";
    save_profile => "保存场景", "Save scene";
    run => "启动", "Start";
    edit => "编辑", "Edit";
    delete => "删除", "Delete";
    confirm_delete => "确认删除", "Confirm delete";
    cancel => "取消", "Cancel";
    apply => "应用", "Apply";
    lid_owned => "Caffeine 正在临时接管合盖设置", "Caffeine temporarily controls lid behavior";
    lid_pending => "检测到未恢复的合盖设置", "Lid settings still need to be restored";
    lid_system => "合盖行为由 Windows 管理", "Windows controls lid behavior";
    battery => "电池保护", "Battery protection";
    threshold => "低电量阈值", "Low battery threshold";
    at_most => "剩余电量低于或等于", "Stop at or below";
    percent_stop => "% 时停止", "% battery";
    threshold_error => "请输入 0 至 100 的整数", "Enter a whole number from 0 to 100.";
    protection_off => "低电量保护已关闭", "Low battery protection is off";
    plugged_only => "仅接通电源时保持唤醒", "Keep awake only when plugged in";
    lid_plugged_only => "仅接通电源时允许合盖唤醒", "Allow closed-lid sessions only when plugged in";
    lid_behavior => "合盖行为", "Lid behavior";
    restore_lid => "恢复系统设置", "Restore lid settings";
    restore_hint => "合盖任务全部结束或退出 Caffeine 后会自动恢复原设置；若上次未恢复成功，可点击下方按钮重试。", "Lid settings return to normal when all closed-lid sessions end or Caffeine exits. If they weren't restored last time, use the button below to try again.";
    charging => "正在充电", "Charging";
    connected => "已连接电源", "Plugged in";
    on_battery => "电池供电", "On battery";
    conditions => "触发条件", "Trigger conditions";
    rule_options => "规则选项", "Rule options";
    unknown => "电源状态未知", "Power source unknown";
    need_ac => "开启了仅接电唤醒，请先接入电源", "Plug in to start a session under your power settings.";
    lid_need_ac => "合盖唤醒仅限接电时使用", "Plug in to keep the laptop awake with its lid closed.";
    low_battery => "已触发低电量保护，请接入电源后再开启", "Low battery protection is active. Plug in to start again.";
    process_hint => "进程名或 PID", "Process name or PID";
    name_hint => "进程名，例如 blender.exe", "Process name, e.g. blender.exe";
    start_hint => "开始 HH:MM", "Start HH:MM";
    bind_help => "开始跟随后，所选应用运行期间会保持唤醒，进程退出或计时结束后自动结束。", "Once linked, Caffeine keeps your computer awake while the selected app runs. The session ends when the process exits or the timer ends.";
    refresh => "搜索 / 刷新", "Search / Refresh";
    searching => "正在读取进程…", "Loading processes…";
    reselect => "重新选择", "Change";
    no_process => "没有找到可绑定的进程", "No available processes found";
    select => "选择", "Select";
    previous => "上一页", "Previous";
    next => "下一页", "Next";
    stop_all => "全部结束", "End all";
    confirm_stop => "确认结束全部任务", "Confirm end all";
    stop_all_help => "所有唤醒和暂停的计时都将结束。自动化规则会在条件下次成立时重新运行。", "Ends all sessions, including paused timers. Rules will run again the next time their conditions are met.";
    new_rule => "新建规则", "New rule";
    edit_rule => "编辑规则", "Edit rule";
    ac_trigger => "接入电源", "Plugged in";
    displays => "多屏显示", "Multiple displays";
    process => "进程运行", "Process";
    schedule => "时间段", "Time range";
    process_help => "按完整进程名匹配，最后一个同名进程退出时结束。", "Match the full process name. The session ends when the last matching process exits.";
    schedule_help => "本地时间，24 小时制。结束早于开始时跨至次日。", "Use local 24-hour time. An earlier end time is on the next day.";
    weekdays_only => "仅周一至周五开始", "Start on weekdays only";
    require_ac => "同时要求接入电源", "Also require external power";
    run_profile => "启动场景", "Scene to start";
    enable_rule => "启用规则", "Enable rule";
    rule_help => "保存后立即检查条件。条件失效或场景计时结束时停止，条件重新成立时再运行。", "Conditions are checked on save. The session ends when the condition clears or the scene expires. It runs again on the next trigger.";
    save_rule => "保存规则", "Save rule";
    need_profile => "先创建一个场景，再设置触发条件。", "Create a scene before adding a rule.";
    need_profile_help => "自动化规则会启动一个场景，请先准备要运行的场景。", "Automation rules start a scene, so create one before adding a rule.";
    to_profiles => "前往场景", "Go to scenes";
    automation_overview => "规则总览", "Automation overview";
    enabled_rules => "已启用", "Enabled";
    no_rules => "还没有自动化规则", "No automation rules yet";
    example => "创建一条规则，让 Caffeine 在条件满足时自动启动指定场景。", "Create a rule to start a selected scene whenever its conditions are met.";
    disabled => "已停用", "Disabled";
    running => "运行中", "Running";
    waiting => "等待触发", "Waiting";
    only_ac => "仅接电", "AC only";
    disable => "停用", "Disable";
    enable => "启用", "Enable";
    weekdays => "周一至周五", "Mon–Fri";
    daily => "每天", "Daily";
    tomorrow => "次日 ", "next day ";
    invalid_range => "起止时间必须有效且不同", "Enter two different, valid times.";
    invalid_process => "请输入可跟随的进程名，例如 blender.exe", "Enter a process name such as blender.exe.";
    too_many => "同时运行的任务过多", "Too many sessions are running.";
    process_error => "无法读取进程列表", "Could not read the process list.";
    process_gone => "目标进程已退出或无法访问", "The process exited or is inaccessible.";
    process_time => "无法确认进程状态，请刷新列表后重试", "Could not verify the process state. Refresh the list and try again.";
    process_changed => "目标进程已更换或退出，请刷新列表", "The process changed or exited. Refresh the list.";
    busy => "后台繁忙，请重试", "The background process is busy. Try again.";
    too_large => "操作内容过长，请重试", "The request is too large. Try again.";
    disconnected => "与后台的连接已断开，请重试", "Lost connection to the background process. Try again.";
    window_failed => "控制中心未能打开，请检查图形驱动后重试。", "The control center could not open. Check your graphics driver and try again.";
    restart => "请重启 Caffeine 重新加载配置", "Restart Caffeine to reload settings.";
    registering => "无法注册窗口类", "Could not register the window class.";
    hidden_window => "无法创建后台窗口", "Could not create the background window.";
    connect_error => "无法连接到已运行的 Caffeine", "Could not connect to the running Caffeine instance.";
    module_error => "无法获取应用程序句柄", "Could not get the application handle.";
    tray_error => "无法创建托盘图标", "Could not create the tray icon.";
    expired => "原任务已到期，请重新选择时间", "This session has expired. Choose a new time.";
    profile_in_use => "场景仍被自动化规则使用，请先修改或删除相关规则", "This scene is in use. Edit or delete its rules first.";
    no_timer => "当前没有运行中的计时", "No timer is running.";
    timer_error => "无法启动系统定时器", "Could not start the system timer.";
    registry_error => "无法保存登录启动设置", "Could not save the sign-in setting.";
    startup_conflict => "另一份 Caffeine 已设置登录启动，请先在该版本中关闭。", "A different copy of Caffeine starts at sign-in. Turn off its startup setting first.";
    rule_limit => "最多保存 64 条规则", "You can save up to 64 rules.";
    rule_id => "规则编号不可用", "Invalid or unavailable rule ID.";
    rule_gone => "规则已删除", "This rule was deleted.";
    profile_missing => "找不到该场景", "Scene not found.";
    profile_length => "场景名称应为 1 至 32 个字符", "Enter a scene name of 1 to 32 characters.";
    profile_duplicate => "已有同名场景", "A scene already has that name.";
    profile_id => "场景编号已用尽", "No scene ID available.";
    profile_limit => "最多保存 64 个场景", "You can save up to 64 scenes.";
    profile_gone => "场景已删除", "This scene was deleted.";
    invalid_config => "电源或场景配置无效", "Invalid power or scene settings.";
    time_format => "请输入 24 小时制时刻，例如 23:30", "Enter a 24-hour time such as 23:30.";
    time_range => "时刻须在 00:00 至 23:59 之间", "Time must be between 00:00 and 23:59.";
    date_range => "日期或时刻超出范围", "Date or time is out of range.";
    dst_error => "该时刻处于夏令时切换区间，请另选时间", "This time overlaps a daylight saving change. Choose another time.";
    duration_zero => "时长必须大于零", "Duration must be greater than zero.";
    duration_overflow => "时长过大", "Duration is too long.";
    wake_error => "Windows 未接受唤醒请求", "Windows did not accept the wake request.";
    scheme_changed => "电源方案或合盖设置已更改，已中断合盖任务", "The power plan or lid settings changed. Closed-lid sessions were interrupted.";
    backup_error => "保存的合盖设置无效", "The saved lid settings are invalid.";
    backup_path => "无法保存合盖恢复信息", "Could not save the lid recovery data.";
}

templates! {
    rule_count(count) => "{count} 条规则", "{count} rules";
    discard_draft(page) => "前往「{page}」？当前页未保存的更改将丢失。", "Go to {page}? Unsaved changes on this page will be lost.";
    delete_profile(name) => "删除场景「{name}」？此操作无法撤销。", "Delete “{name}”? This cannot be undone.";
    interrupt_tasks(count) => "将结束 {count} 个跟随应用或自动化任务。受影响的应用需要重新选择。", "This will end {count} linked or automated sessions. You will need to link affected apps again.";
    reset_idle(value) => "上一个任务已结束。将时长设为「{value}」并保持关闭？", "The previous session ended. Set the duration to “{value}” and leave the switch off?";
    other_running(count) => "另有 {count} 个任务正在保持唤醒", "Other sessions keeping awake · {count}";
    paused_left(time) => "已暂停 · 剩余 {time}", "Paused · {time} left";
    today_end(time) => "今天 {time} 结束", "Ends today at {time}";
    replace_with(name) => "切换到「{name}」并立即启动？当前进度将清除。", "Switch to “{name}” and start now? This clears your current progress.";
    restart_with(name) => "重新启动「{name}」？当前进度将清除。", "Restart “{name}”? This clears your current progress.";
    reset_running(value) => "从现在起将时长改为「{value}」？", "Change the duration to “{value}” starting now?";
    reset_paused(value) => "将时长重设为「{value}」？原进度将清除，仍保持暂停。", "Reset the duration to “{value}”? This clears your progress and leaves the timer paused.";
    window_error(error) => "控制中心启动失败：{error}", "Could not open the control center: {error}";
    lid_error(error) => "无法恢复合盖设置：{error}", "Could not restore lid settings: {error}";
    read_only(error) => "配置只读，偏好仅本次生效 · {error}", "Settings are read-only. Preferences apply only this time · {error}";
    temporary(error) => "更改仅本次生效 · {error}", "Changes apply only this time · {error}";
    startup_error(status) => "登录启动设置失败（{status}）", "Could not change sign-in settings ({status})";
    config_load(error) => "无法读取 settings.json：{error}", "Could not read settings.json: {error}";
    config_migrate(error) => "无法迁移旧配置：{error}", "Could not migrate old settings: {error}";
    config_save(error) => "无法保存配置：{error}", "Could not save settings: {error}";
    backup_cleanup(error) => "无法清理合盖恢复文件：{error}", "Could not remove the lid recovery file: {error}";
    ac_error(error) => "接电 · {error}", "AC · {error}";
    dc_error(error) => "电池 · {error}", "Battery · {error}";
    scheme_error(error) => "应用方案 · {error}", "Apply power plan · {error}";
    windows_error(status) => "Windows 错误 {status}", "Windows error {status}";
    icon_error(resource) => "无法加载托盘图标 {resource}", "Could not load tray icon {resource}";
    remaining(time) => "剩余 {time}", "{time} left";
    task_count(count) => "\n其他任务 · {count}", "\nOther sessions · {count}";
    process_active(name) => "{name} 运行时", "While {name} runs";
    combined(behavior) => "当前合并效果 · {behavior}", "Combined effect · {behavior}";
    current_threshold(value) => "当前阈值 {value}%  ·  仅使用电池时生效，填写 0 关闭", "Current threshold · {value}% on battery. Enter 0 to turn off.";
    ends_at(time) => "预计 {time} 结束", "Ends around {time}";
    until_time(time) => "至 {time}", "Until {time}";
    hours(count) => "{count} 小时", "{count} hr";
    short_minutes(count) => "{count} 分钟", "{count} min";
}

pub(crate) fn quick_label(minutes: u64) -> String {
    if minutes.is_multiple_of(60) {
        hours(minutes / 60)
    } else {
        short_minutes(minutes)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_message_has_both_translations() {
        for (key, zh, en) in MESSAGES {
            assert!(!zh.trim().is_empty() && !en.trim().is_empty(), "{key}");
            assert!(
                !zh.contains("手动任务") && !en.to_lowercase().contains("manual session"),
                "{key}"
            );
            assert!(
                !zh.is_ascii() && !en.chars().any(|ch| ('一'..='鿿').contains(&ch)),
                "{key}"
            );
        }
    }

    #[test]
    fn windows_display_language_and_override_are_independent() {
        for id in [0x0804, 0x0404, 0x0c04] {
            assert_eq!(Language::System.resolve(id), Language::Chinese);
            assert_eq!(Language::English.resolve(id), Language::English);
        }
        for id in [0, 0x0409, 0x0411] {
            assert_eq!(Language::System.resolve(id), Language::English);
            assert_eq!(Language::Chinese.resolve(id), Language::Chinese);
        }
    }
}
