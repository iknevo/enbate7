"""A text field that keeps its text in the file it is given (dictate.sh)."""

import sys
import tkinter

root = tkinter.Tk()
root.geometry("700x300+0+0")
text = tkinter.Text(root)
text.pack()


def save():
    with open(sys.argv[1], "w") as file:
        file.write(text.get("1.0", "end-1c"))
    root.after(200, save)


root.after(500, lambda: (root.focus_force(), text.focus_force()))
save()
root.mainloop()
