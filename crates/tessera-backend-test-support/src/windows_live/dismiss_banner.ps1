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
$close = $elements | Where-Object {
    $_.Current.ControlType -eq [System.Windows.Automation.ControlType]::Button -and
    ($_.Current.AutomationId -in 'CloseButton', 'DismissButton' -or $_.Current.Name -in 'Close notification', 'Dismiss notification', 'Close', 'Dismiss')
} | Select-Object -First 1
if (!$close) { exit 2 }
$close.GetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern).Invoke()
