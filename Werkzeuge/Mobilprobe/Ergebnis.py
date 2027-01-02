"""Accept both stages only on the same simulated device and app profile."""

from pathlib import Path
import json
import sys

folder = Path(sys.argv[1])
phase = sys.argv[2]
report = json.loads((folder / f"{phase}.json").read_text("utf8"))
print(json.dumps(report, ensure_ascii=False))
if not report.get("ok") or report["phase"] != phase or not report["crypto"] or not report["storage"]:
    raise SystemExit("Local storage or UI check failed.")
if not report["project"] or report["revision"] < 1:
    raise SystemExit("Missing revision.")
if phase == "initial":
    if len(sys.argv) > 3 and sys.argv[3] == "android" and report["activityCount"] < 2:
        raise SystemExit("The Android view was not reattached.")
    if report["steps"] != ["project", "photo", "measure", "undo", "redo", "it", "en"]:
        raise SystemExit("Missing user action.")
else:
    first = json.loads((folder / "initial.json").read_text("utf8"))
    if len(sys.argv) > 3 and sys.argv[3] == "android" and first["processId"] == report["processId"]:
        raise SystemExit("The Android process did not restart.")
    if any(first[name] != report[name] for name in ("project", "revision")):
        raise SystemExit("Cold start changed the survey.")
    if report["steps"] != ["coldStart", "encrypt", "verify", "restore"] or report["bytes"] < 48:
        raise SystemExit("Missing offline round trip.")
