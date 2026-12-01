# Demo GIF for flying-toasters.
#
# The checked-in demo.gif was produced with VHS
# (https://github.com/charmbracelet/vhs) after a release build:
#
#   cargo build --release
#   docker run --rm -v "$PWD:/vhs" ghcr.io/charmbracelet/vhs demo.tape
#
# A local vhs install works the same way: `vhs demo.tape`.
# The container must be able to execute ./target/release/flying-toasters
# (same architecture, compatible glibc).

Output demo.gif

Set Shell bash
Set FontSize 14
Set Columns 84
Set Rows 26
Set Padding 0
Set Margin 0
Set LineHeight 1.0
Set Framerate 10
Set PlaybackSpeed 1.0
Set TypingSpeed 5ms
Set CursorBlink false
Set Theme { "name": "Black", "black": "#000000", "red": "#cc2418", "green": "#3c7a3c", "yellow": "#b57614", "blue": "#076678", "magenta": "#8f3f71", "cyan": "#427b58", "white": "#d5c4a1", "brightBlack": "#665c54", "brightRed": "#fb4934", "brightGreen": "#b8bb26", "brightYellow": "#fabd2f", "brightBlue": "#83a598", "brightMagenta": "#d3869b", "brightCyan": "#8ec07c", "brightWhite": "#fbf1c7", "background": "#000000", "foreground": "#fbf1c7", "selection": "#3c3836", "cursor": "#fbf1c7" }

Env COLORTERM truecolor

# Start off-camera so the GIF is the animation, not the shell prompt.
Hide
Type "./target/release/flying-toasters --seed 42 --color truecolor --speed 1.5 --fps 30"
Enter
Sleep 1s
Show

# Long enough to see a flap cycle and a diagonal crossing.
Sleep 7s
