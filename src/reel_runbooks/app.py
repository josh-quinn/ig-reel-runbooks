"""The app is a program of its own, `reel-runbooks-app`, installed beside this tool."""
import shutil

PROGRAM = "reel-runbooks-app"
INSTALL_HINT = "run ./scripts/install.sh in the reel-runbooks checkout"


def find() -> str | None:
    return shutil.which(PROGRAM)
