# SPDX-License-Identifier: GPL-3.0-or-later
# The caller identified this native handle as a visible ShellExperienceHost banner.
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName UIAutomationClient,UIAutomationTypes
$banner = [System.Windows.Automation.AutomationElement]::FromHandle($bannerHandle)
if (!$banner -or $banner.Current.NativeWindowHandle -ne $bannerHandle.ToInt64() -or $banner.Current.IsOffscreen) { exit 2 }
$elements = $banner.FindAll([System.Windows.Automation.TreeScope]::Descendants,
    [System.Windows.Automation.Condition]::TrueCondition)
$text = @($elements | Where-Object {
    $_.Current.ControlType -eq [System.Windows.Automation.ControlType]::Text -and $_.Current.Name
} | ForEach-Object { $_.Current.Name } | Select-Object -Unique)
[Console]::WriteLine("Windows notification before fixture: {0}; {1}", $banner.Current.Name, ($text -join ' | '))
# The window name below is the English one.
if ((Get-UICulture).TwoLetterISOLanguageName -ne 'en') { exit 3 }
# Notification Center is a window of the same process, and it lists the notices of every application.
# The first text of a banner is its sender.
if ($banner.Current.Name -ne 'New notification' -or $text[0] -notin 'Tessera', 'Tessera test') { exit 2 }
$close = $elements | Where-Object {
    $_.Current.ControlType -eq [System.Windows.Automation.ControlType]::Button -and
    ($_.Current.AutomationId -in 'CloseButton', 'DismissButton' -or $_.Current.Name -in 'Close notification', 'Dismiss notification', 'Close', 'Dismiss')
} | Select-Object -First 1
if (!$close) {
    $buttons = @($elements | Where-Object { $_.Current.ControlType -eq [System.Windows.Automation.ControlType]::Button } |
        ForEach-Object { "$($_.Current.AutomationId)=$($_.Current.Name)" })
    [Console]::WriteLine("Windows notification has no accessible dismiss button; buttons: {0}", ($buttons -join ' | '))
    exit 2
}
$close.GetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern).Invoke()
