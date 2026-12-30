// Drawn without the graphics driver, see shell.qml.
//@ pragma Env QT_QUICK_BACKEND=software
//@ pragma AppId revive-freecell
import Quickshell
import "rules/patience.js" as Rules

ShellRoot {
    Patience {
        id: win
        rules: Rules.games.freecell
    }
}
