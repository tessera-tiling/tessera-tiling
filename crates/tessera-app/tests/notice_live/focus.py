# SPDX-License-Identifier: GPL-3.0-or-later
"""An independent keyboard target. Even temporary focus loss ends the probe."""
import tkinter as tk

window = tk.Tk()
window.title("Focus check")
window.geometry("300x80+40+40")
tk.Label(window, text="Click here first, then press the notice.").pack()


def armed(event):
    if event.widget == window:
        window.bind("<FocusOut>", lambda _: window.destroy())
        print("focused", flush=True)


window.bind("<FocusIn>", armed)
window.after(30000, window.destroy)
window.mainloop()
