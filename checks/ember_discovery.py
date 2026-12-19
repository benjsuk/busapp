import re
import urllib.request
from urllib.parse import urljoin
from html.parser import HTMLParser

def download(url):
    try:
        with urllib.request.urlopen(urllib.request.Request(url, headers={"User-Agent":"Busmap data integration"}), timeout=15) as response:
            return response.read().decode('utf-8', 'replace')
    except Exception as error:
        print(url, str(error))
        return ""

class Scripts(HTMLParser):
    urls = []
    def handle_starttag(self, tag, attrs):
        attrs = dict(attrs)
        if tag == "script" and attrs.get("src"):
            self.urls.append(attrs["src"])

base="https://www.ember.to/map/"
site=download(base)
parser=Scripts(); parser.feed(site)
print("SCRIPTS",parser.urls)
for path in parser.urls[:20]:
    content=download(urljoin(base,path))
    print("JS",path,len(content))
    for m in re.finditer(r'https?://[^"\s\x27`<>]{5,200}|["\x27`]/(?:api|v1|v2|map|gtfs|journeys|locations|stops|routes|trips|vehicles|tracking)[^"\x27`\s]{0,120}',content):
        value=m.group()
        if re.search(r'ember|gtfs|/api/|/routes|/vehicles|/stops|/trips|/journeys|/tracking',value,re.I):
            print("ENDPOINT",value[:200])
    for m in list(re.finditer(r'api\.ember\.to|/v1/|/v2/|/api/|gtfs',content,re.I))[:40]:
        print("CONTEXT",content[max(0,m.start()-65):m.end()+90])
for repo in ["jclgoodwin/bustimes.org","bustimes/bustimes.org"]:
    for branch in ["master","main"]:
        for path in ["vehicles/management/commands/import_gtfsr_ember.py","bustimes/management/commands/import_gtfs_ember.py"]:
            data=download(f"https://raw.githubusercontent.com/{repo}/{branch}/{path}")
            if data:print("IMPORTER",repo,branch,path,data[:12000])
