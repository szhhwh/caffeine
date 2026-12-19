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
    manual_lid => "手动任务阻止合盖睡眠", "Keep awake with lid closed in manual sessions";
    end_on_exit => "应用退出时结束", "Ends when the app closes";
    order => "场景顺序", "Preset order";
    earlier => "向上移动", "Move up";
    later => "向下移动", "Move down";
    no_sessions => "当前没有运行中的任务", "No sessions running";
    off => "未开启", "Off";
    last_minute => "将在 1 分钟内结束", "Ends in less than a minute";
    end_manual => "结束手动任务", "End manual session";
    change_running => "应用后将从现在开始重新计时。", "Applying restarts the timer from now.";
    change_paused => "应用后会清除暂停的计时，开关保持关闭。", "Applying clears the paused timer and leaves the switch off.";
    more => "更多", "More";
    back => "返回", "Back";
    keep_awake => "保持唤醒", "Keep awake";
    session_changed => "任务状态已变化，请核对后重试。", "Sessions changed. Review them and try again.";
    pause_manual => "应用后将暂停手动任务。", "Applying will pause the manual session.";
    delete_rule => "删除这条规则？它正在运行的任务也会结束。", "Delete this rule and end any session it started?";
    link_app => "跟随应用", "Link an app";
    session_list => "运行任务", "Sessions";
    session_length => "时长", "Duration";
    screen_label => "屏幕", "Display";
    set_time => "自定义时长", "Custom duration";
    power_lid => "电源与合盖", "Power & lid";
    preferences => "偏好设置", "Preferences";
    quit_app => "退出 Caffeine", "Quit Caffeine";
    quit_help => "退出会暂停手动任务、结束独立任务并恢复合盖设置。只想关闭窗口，请用右上角的关闭按钮。", "Quitting pauses your manual session, ends other sessions and restores lid settings. Use the window close button to keep Caffeine running.";
    reduced => "减少动画", "Reduce motion";
    reduced_os => "Windows 已关闭动画效果", "Windows animations are disabled.";
    title => "Caffeine · 控制中心", "Caffeine · Control Center";
    home => "概览", "Overview";
    profiles => "场景预设", "Presets";
    rules => "自动化", "Automation";
    minimize => "最小化", "Minimize";
    maximize => "最大化", "Maximize";
    restore => "还原", "Restore";
    close => "关闭控制中心", "Close control center";
    ready => "后台已就绪", "Ready";
    pending => "正在尝试恢复系统设置", "System restore pending";
    system => "跟随系统", "System";
    light => "浅色", "Light";
    dark => "深色", "Dark";
    appearance => "外观", "Appearance";
    language => "语言", "Language";
    startup => "登录 Windows 后在托盘启动", "Start in the tray when I sign in to Windows";
    notify => "手动计时结束时通知我", "Notify me when my manual timer ends";
    shortcuts => "托盘操作", "Tray controls";
    tray_help => "左键开启或暂停手动任务，中键为运行中的手动计时续杯 15 分钟，右键打开菜单。", "Left-click to start or pause a manual session. Middle-click to add 15 minutes to a running timer. Right-click for the menu.";
    close_help => "关闭控制中心后，后台仍会运行。要释放全部唤醒请求，请从托盘菜单退出。", "Closing the control center keeps Caffeine running. Quit from the tray to release all wake requests.";
    open => "打开控制中心", "Open control center";
    autostart => "开机自启动", "Start at sign-in";
    quit => "退出", "Quit";
    idle => "Caffeine · 未激活", "Caffeine · Idle";
    finished => "手动唤醒任务已结束", "Your manual session has ended.";
    paused => "已暂停", "Paused";
    stop => "结束", "End";
    extend => "续杯 15 分钟", "Add 15 min";
    start_manual => "开启手动任务", "Start manual session";
    manual => "手动任务", "Manual session";
    no_limit => "不限时", "Unlimited";
    scheduled => "定时运行", "Timer running";
    fixed_pause => "已暂停 · 截止时间不变", "Paused · End time stays fixed";
    until_paused => "已开启 · 不限时", "On · No time limit";
    custom => "自定义…", "Custom…";
    screen => "保持屏幕常亮", "Keep the display on";
    lid => "阻止合盖睡眠", "Stay awake with the lid closed";
    ventilation => "合盖运行时请保持散热，放入包内前请先结束任务。", "Keep vents clear with the lid closed. End the session before putting your laptop in a bag.";
    countdown => "倒计时", "Countdown";
    until => "指定时间", "End at";
    unlimited_hint => "持续保持唤醒，直到结束任务或触发电源保护。", "Stay awake until the session ends or power protection intervenes.";
    duration => "持续时间", "Duration";
    minutes => "分钟", "minutes";
    end => "结束时刻", "End time";
    local => "本地时间", "Local time";
    fixed_hint => "使用 24 小时制。若今天的时刻已过，将在明天结束。暂停不会顺延截止时间。", "Use 24-hour time. A time that has passed means tomorrow. Pausing does not move the end time.";
    lid_warning => "运行时会临时修改合盖设置，请保持设备通风。", "This temporarily changes the lid setting. Keep the laptop ventilated.";
    start_binding => "启动独立绑定任务", "Start linked session";
    replace => "替换当前手动任务", "Replace manual session";
    duration_hint => "持续时间（分钟）", "Duration in minutes";
    end_hint => "结束时刻 HH:MM", "End time HH:MM";
    minute_error => "请填写有效的整数分钟数", "Enter a whole number of minutes.";
    display_on => "保持亮屏", "Display on";
    display_off => "允许熄屏", "Display may sleep";
    display_on_lid => "保持亮屏 · 阻止合盖睡眠", "Display on · Lid sleep blocked";
    display_off_lid => "允许熄屏 · 阻止合盖睡眠", "Display may sleep · Lid sleep blocked";
    profile_name => "预设名称", "Preset name";
    new_profile => "新建预设", "New preset";
    edit_profile => "编辑预设", "Edit preset";
    pin => "固定到托盘菜单", "Pin to tray menu";
    save_profile => "保存预设", "Save preset";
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
    restore_hint => "合盖任务全部结束或程序退出时会恢复原方案。若程序异常中断，下次启动时会重试恢复。", "The last closed-lid session restores your settings when it ends. Caffeine also restores them on exit and retries after an unexpected shutdown.";
    charging => "正在充电", "Charging";
    connected => "已连接电源", "Plugged in";
    on_battery => "电池供电", "On battery";
    unknown => "电源状态未知", "Power source unknown";
    need_ac => "开启了仅接电唤醒，请先接入电源", "Plug in to start a session under your power settings.";
    lid_need_ac => "合盖唤醒仅限接电时使用", "Plug in to keep the laptop awake with its lid closed.";
    low_battery => "已触发低电量保护，请接入电源后再开启", "Low battery protection is active. Plug in to start again.";
    process_hint => "进程名或 PID", "Process name or PID";
    name_hint => "进程名，例如 blender.exe", "Process name, e.g. blender.exe";
    start_hint => "开始 HH:MM", "Start HH:MM";
    bind_help => "进程退出或计时结束时自动停止，以先发生的为准。手动任务不受影响。", "Ends when the process exits or the timer expires, whichever comes first. Your manual session is unchanged.";
    refresh => "搜索 / 刷新", "Search / Refresh";
    searching => "正在读取进程…", "Loading processes…";
    reselect => "重新选择", "Change";
    no_process => "没有找到可绑定的进程", "No available processes found";
    select => "选择", "Select";
    previous => "上一页", "Previous";
    next => "下一页", "Next";
    stop_all => "全部结束", "End all";
    confirm_stop => "确认结束全部任务", "Confirm end all";
    stop_all_help => "也会清除手动任务。自动化规则将在条件下次成立时再次运行。", "This also clears the manual session. Rules will run again the next time their conditions are met.";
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
    run_profile => "运行预设", "Preset to run";
    enable_rule => "启用规则", "Enable rule";
    rule_help => "保存后立即检查条件。条件失效或预设计时结束时停止，条件重新成立时再运行。", "Conditions are checked on save. The session ends when the condition clears or the preset expires. It runs again on the next trigger.";
    save_rule => "保存规则", "Save rule";
    need_profile => "先创建一个预设，再设置触发条件。", "Create a preset before adding a rule.";
    to_profiles => "前往场景预设", "Go to presets";
    independent => "各条规则独立运行，停止一条不会结束其他任务。", "Stopping one rule leaves other sessions running.";
    no_rules => "还没有自动化规则", "No automation rules yet";
    example => "例如，连接第二块屏幕时启动会议演示，断开后自动结束。", "For example, start a presentation when you connect a second display and end it when you disconnect.";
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
    process_time => "无法核对进程创建时间", "Could not verify when the process started.";
    process_changed => "目标进程已更换或退出，请刷新列表", "The process changed or exited. Refresh the list.";
    busy => "后台繁忙，请重试", "The background process is busy. Try again.";
    too_large => "控制中心消息过长", "Control center message is too large.";
    disconnected => "控制中心已断开连接或消息过长", "Control center disconnected or message too large.";
    window_failed => "控制中心未能打开，请检查图形驱动后重试。", "The control center could not open. Check your graphics driver and try again.";
    restart => "请重启 Caffeine 重新加载配置", "Restart Caffeine to reload settings.";
    registering => "无法注册窗口类", "Could not register the window class.";
    hidden_window => "无法创建后台窗口", "Could not create the background window.";
    connect_error => "无法连接到已运行的 Caffeine", "Could not connect to the running Caffeine instance.";
    module_error => "无法获取应用程序句柄", "Could not get the application handle.";
    tray_error => "无法创建托盘图标", "Could not create the tray icon.";
    expired => "原任务已到期，请重新选择时间", "This session has expired. Choose a new time.";
    profile_in_use => "预设仍被自动化规则使用，请先修改或删除相关规则", "This preset is in use. Edit or delete its rules first.";
    no_timer => "当前没有运行中的计时", "No timer is running.";
    timer_error => "无法启动系统定时器", "Could not start the system timer.";
    registry_error => "无法写入开机自启动设置", "Could not write the startup setting.";
    startup_conflict => "另一份 Caffeine 已设置登录启动，请先在该版本中关闭。", "A different copy of Caffeine starts at sign-in. Turn off its startup setting first.";
    rule_limit => "最多保存 64 条规则", "You can save up to 64 rules.";
    rule_id => "规则编号不可用", "Invalid or unavailable rule ID.";
    rule_gone => "规则已删除", "This rule was deleted.";
    profile_missing => "找不到该预设", "Preset not found.";
    profile_length => "预设名称应为 1 至 32 个字符", "Enter a preset name of 1 to 32 characters.";
    profile_duplicate => "已有同名预设", "A preset already has that name.";
    profile_id => "预设编号已用尽", "No preset ID available.";
    profile_limit => "最多保存 64 个预设", "You can save up to 64 presets.";
    profile_gone => "预设已删除", "This preset was deleted.";
    invalid_config => "电源或预设配置无效", "Invalid power or preset settings.";
    time_format => "请输入 24 小时制时刻，例如 23:30", "Enter a 24-hour time such as 23:30.";
    time_range => "时刻须在 00:00 至 23:59 之间", "Time must be between 00:00 and 23:59.";
    date_range => "日期或时刻超出范围", "Date or time is out of range.";
    dst_error => "该时刻处于夏令时切换区间，请另选时间", "This time overlaps a daylight saving change. Choose another time.";
    duration_zero => "时长必须大于零", "Duration must be greater than zero.";
    duration_overflow => "时长过大", "Duration is too long.";
    wake_error => "Windows 未接受唤醒请求", "Windows did not accept the wake request.";
    scheme_changed => "电源方案或合盖设置已更改，已中断合盖任务", "The power plan or lid settings changed. Closed-lid sessions were interrupted.";
    backup_error => "合盖备份无效", "Invalid lid settings backup.";
    backup_path => "合盖备份路径无效", "Invalid lid backup path.";
}

templates! {
    delete_profile(name) => "删除场景「{name}」？此操作无法撤销。", "Delete “{name}”? This cannot be undone.";
    interrupt_tasks(count) => "将结束 {count} 个独立任务。已结束的应用绑定需要重新创建。", "Independent sessions to end: {count}. You will need to link affected apps again.";
    reset_idle(value) => "上一个任务已结束。将时长设为「{value}」并保持关闭？", "The previous session ended. Set the duration to “{value}” and leave the switch off?";
    other_running(count) => "其他唤醒任务 {count} 个", "Other sessions · {count}";
    paused_left(time) => "已暂停 · 剩余 {time}", "Paused · {time} left";
    today_end(time) => "今天 {time} 结束", "Ends today at {time}";
    replace_with(name) => "用「{name}」替换当前手动任务？", "Replace the manual session with “{name}”?";
    reset_running(value) => "从现在开始，时长改为「{value}」？", "Change the duration to “{value}” starting now?";
    reset_paused(value) => "清除暂停的计时并将时长设为「{value}」？开关将保持关闭。", "Clear the paused timer and use “{value}”? The switch will stay off.";
    window_error(error) => "控制中心启动失败：{error}", "Could not open the control center: {error}";
    lid_error(error) => "无法恢复合盖设置：{error}", "Could not restore lid settings: {error}";
    read_only(error) => "配置只读，偏好仅本次生效 · {error}", "Settings are read-only. Preferences apply only this time · {error}";
    temporary(error) => "更改仅本次生效 · {error}", "Changes apply only this time · {error}";
    startup_error(status) => "开机自启动设置失败（{status}）", "Could not change startup settings ({status})";
    config_load(error) => "无法读取 settings.json：{error}", "Could not read settings.json: {error}";
    config_migrate(error) => "无法迁移旧配置：{error}", "Could not migrate old settings: {error}";
    config_save(error) => "无法保存配置：{error}", "Could not save settings: {error}";
    backup_cleanup(error) => "无法清理合盖备份：{error}", "Could not remove the lid backup: {error}";
    ac_error(error) => "接电 · {error}", "AC · {error}";
    dc_error(error) => "电池 · {error}", "Battery · {error}";
    scheme_error(error) => "应用方案 · {error}", "Apply power plan · {error}";
    windows_error(status) => "Windows 错误 {status}", "Windows error {status}";
    icon_error(resource) => "无法加载托盘图标 {resource}", "Could not load tray icon {resource}";
    remaining(time) => "\n手动任务剩余 {time}", "\nManual time left · {time}";
    task_count(count) => "\n独立任务 · {count}", "\nIndependent sessions · {count}";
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
