"""Increment the shared semver patch and native build number."""
from pathlib import Path
import re
import sys

cargo = Path("Cargo.toml")
text = cargo.read_text()
old = re.search(r'^version = "(\d+\.\d+\.\d+)"',text,re.M).group(1)
major,minor,patch = map(int,old.split("."))
version = (f"{major+1}.0.0" if "--major" in sys.argv else
           f"{major}.{minor+1}.0" if "--minor" in sys.argv else
           f"{major}.{minor}.{patch+1}")
cargo.write_text(text.replace(f'version = "{old}"',f'version = "{version}"',1))
lock = Path("Cargo.lock")
lock.write_text(lock.read_text().replace(f'name = "busapp"\nversion = "{old}"',f'name = "busapp"\nversion = "{version}"',1))
ios = Path("ios/project.yml")
ios.write_text(re.sub(r'(CURRENT_PROJECT_VERSION: )(\d+)',lambda m:m[1]+str(int(m[2])+1),ios.read_text().replace(f'MARKETING_VERSION: "{old}"',f'MARKETING_VERSION: "{version}"')))
sw = Path("web/sw.js")
sw.write_text(re.sub(r"const version='busmap-[0-9.]+'",f"const version='busmap-{version}'",sw.read_text()))
windows_manifest = Path("windows/Cargo.toml")
if windows_manifest.exists():
    windows_manifest.write_text(re.sub(r'^version = "\d+\.\d+\.\d+"',f'version = "{version}"',windows_manifest.read_text(),count=1,flags=re.M))
windows_lock = Path("windows/Cargo.lock")
if windows_lock.exists():
    windows_lock.write_text(re.sub(r'(name = "busmap-windows"\nversion = ")[^"]+(\")',lambda m:m[1]+version+m[2],windows_lock.read_text(),count=1))
print(version)
