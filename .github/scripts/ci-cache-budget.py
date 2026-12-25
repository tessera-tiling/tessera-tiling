import json
import os
from pathlib import Path
import subprocess
import urllib.error
import urllib.request


# Leave 500 MB below the owner's 10 GB ceiling for release caches.
LIMIT = 9_500_000_000


def permitted(usage, size):
    return usage + size <= LIMIT


def main():
    cargo = Path(os.environ.get("CARGO_HOME", str(Path.home() / ".cargo")))
    paths = [cargo / name for name in ("bin", ".crates.toml", ".crates2.json", "registry", "git")]
    paths.append(Path("target"))
    try:
        total = 0
        for path in paths:
            if path.exists():
                result = subprocess.run(["du", "-sk", str(path)], check=True, capture_output=True, text=True)
                total += int(result.stdout.split()[0]) * 1024
        url = f"{os.environ['GITHUB_API_URL']}/repos/{os.environ['GITHUB_REPOSITORY']}/actions/cache/usage"
        request = urllib.request.Request(url, headers={"Authorization": f"Bearer {os.environ['GH_TOKEN']}", "Accept": "application/vnd.github+json"})
        with urllib.request.urlopen(request, timeout=15) as response:
            usage = json.load(response)["active_caches_size_in_bytes"]
        if not isinstance(usage, int) or usage < 0:
            raise ValueError("invalid cache usage")
        print(f"Cache usage: {usage} bytes; estimated candidate: {total} bytes; ceiling: {LIMIT} bytes")
        if permitted(usage, total):
            with open(os.environ["GITHUB_OUTPUT"], "a", encoding="utf-8") as output:
                output.write("save=true\n")
        else:
            print("::warning::Dependency cache not saved: repository cache budget exceeded.")
    except (OSError, ValueError, KeyError, subprocess.SubprocessError, urllib.error.URLError) as error:
        print(f"::warning::Dependency cache not saved: cache budget check failed ({type(error).__name__}).")


if __name__ == "__main__":
    main()
