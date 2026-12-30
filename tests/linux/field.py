"""A text field that keeps its text in the file it is given (dictate.sh)."""

import os
import sys
import tkinter

root = tkinter.Tk()
root.geometry("700x300+0+0")
text = tkinter.Text(root)
text.pack()


def save():
    # Renamed into place, so a reader never finds it half written.
    with open(sys.argv[1] + ".new", "w") as file:
        file.write(text.get("1.0", "end-1c"))
    os.replace(sys.argv[1] + ".new", sys.argv[1])
    root.after(200, save)


root.after(500, lambda: (root.focus_force(), text.focus_force()))
save()
root.mainloop()
