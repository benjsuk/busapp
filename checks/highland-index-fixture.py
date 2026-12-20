"""Offline contract test for the Highland Council TransXChange indexer."""
import json
import subprocess
import tempfile
import zipfile
from pathlib import Path

xml = '''<TransXChange><StopPoints>
<StopPoint id="A"><AtcoCode>A</AtcoCode><Place><Location><Latitude>57.477</Latitude><Longitude>-4.225</Longitude></Location></Place></StopPoint>
<StopPoint id="B"><AtcoCode>B</AtcoCode><Place><Location><Latitude>57.480</Latitude><Longitude>-4.220</Longitude></Location></Place></StopPoint>
<AnnotatedStopPointRef><StopPointRef>A</StopPointRef><CommonName>Start</CommonName></AnnotatedStopPointRef>
<AnnotatedStopPointRef><StopPointRef>B</StopPointRef><CommonName>End</CommonName></AnnotatedStopPointRef></StopPoints>
<Services><Service id="svc"><OperatingPeriod><StartDate>2026-01-01</StartDate><EndDate>2027-01-01</EndDate></OperatingPeriod><Lines><Line><LineName>HC1</LineName></Line></Lines>
<JourneyPattern id="jp"><Direction>outbound</Direction><DestinationDisplay>End</DestinationDisplay><JourneyPatternSectionRefs>sec</JourneyPatternSectionRefs></JourneyPattern>
<JourneyPatternSection id="sec"><JourneyPatternTimingLink id="link"><From><StopPointRef>A</StopPointRef></From><To><StopPointRef>B</StopPointRef></To><RouteLinkRef>r</RouteLinkRef><RunTime>PT10M</RunTime></JourneyPatternTimingLink></JourneyPatternSection>
<RouteLink id="r"><Track><Mapping><Location><Latitude>57.477</Latitude><Longitude>-4.225</Longitude></Location><Location><Latitude>57.480</Latitude><Longitude>-4.220</Longitude></Location></Mapping></Track></RouteLink>
</Service></Services><VehicleJourneys><VehicleJourney><ServiceRef>svc</ServiceRef><JourneyPatternRef>jp</JourneyPatternRef><DepartureTime>08:00:00</DepartureTime><VehicleJourneyCode>T1</VehicleJourneyCode><OperatingProfile><RegularDayType><DaysOfWeek><MondayToSunday/></DaysOfWeek></RegularDayType><SpecialDaysOperation><DaysOfNonOperation><Date>2026-12-25</Date></DaysOfNonOperation></SpecialDaysOperation></OperatingProfile></VehicleJourney></VehicleJourneys></TransXChange>'''

with tempfile.TemporaryDirectory() as tmp:
    temp = Path(tmp)
    source, output = temp / "feed.zip", temp / "index"
    with zipfile.ZipFile(source, "w") as archive:
        archive.writestr("network.xml", xml)
    subprocess.run(["python3", "scripts/highland-index.py", str(output), str(source)], check=True, capture_output=True, text=True)
    records = json.loads((output / "network.json").read_text())
    assert len(records) == 1
    pattern = records[0]
    assert pattern["line"] == "HC1" and len(pattern["shape"]) == 2
    assert pattern["trips"] == [["T1", 28800, 127, [], ["2026-12-25"]]]
print("Highland TransXChange route, service date and exception indexing passed")
