"""Commit a built binary into the repo (dist/) through the Contents API. Usage: save_binary.py <file> <dist-name>"""
import base64, json, os, subprocess, sys, time
src, name = sys.argv[1], sys.argv[2]
repo, sha = os.environ["GITHUB_REPOSITORY"], os.environ["GITHUB_SHA"]
content = base64.b64encode(open(src, "rb").read()).decode()
path = f"repos/{repo}/contents/dist/{name}"
for attempt in range(5):
    old = subprocess.run(["gh", "api", f"{path}?ref=main", "-q", ".sha"], capture_output=True, text=True).stdout.strip()
    body = {"message": f"Build {name} for {sha}", "content": content, "branch": "main"}
    if old:
        body["sha"] = old
    json.dump(body, open("_body.json", "w"))
    r = subprocess.run(["gh", "api", "-X", "PUT", path, "--input", "_body.json"], capture_output=True, text=True)
    if r.returncode == 0:
        print("saved", name); break
    print(r.stderr); time.sleep(5 + attempt * 5)
else:
    sys.exit(1)
