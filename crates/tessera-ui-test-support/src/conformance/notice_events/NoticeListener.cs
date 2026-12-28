// SPDX-License-Identifier: GPL-3.0-or-later
using System;
using System.Windows.Automation;

public static class NoticeListener {
    static int pid = int.Parse(Environment.GetEnvironmentVariable("NOTICE_PID"));

    public static void Listen() {
        Automation.AddAutomationEventHandler(AutomationElementIdentifiers.LiveRegionChangedEvent,
            AutomationElement.RootElement, TreeScope.Subtree, Heard);
    }

    static void Heard(object sender, AutomationEventArgs args) {
        try {
            var current = ((AutomationElement)sender).Current;
            // An event without a name says nothing: the region lost its words.
            if (current.ProcessId == pid && current.Name != "") Console.WriteLine(current.Name.Replace("\n", " ").Replace("\r", " "));
        } catch (ElementNotAvailableException) {}
    }
}
