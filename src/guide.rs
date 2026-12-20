//! Shared active journey instructions for native and web clients.
use serde_json::{json,Value};
pub fn steps(d:&Value)->Value {
 let route=&d["route"];let mut steps=vec![];
 for leg in route["legs"].as_array().into_iter().flatten(){
  let line=leg["line"].as_str().unwrap_or("Bus");
  let from=leg["from"]["title"].as_str().unwrap_or("Boarding stop");
  let to=leg["to"]["title"].as_str().unwrap_or("Destination stop");
  steps.push(json!({"tripId":leg["tripId"],"mode":"walk","title":format!("Walk to {from}"),"detail":format!("Take {line} at {}",leg["depart"].as_str().unwrap_or("the scheduled time")),"point":leg["from"],"action":"I'm at the stop","at":leg["start"]}));
  steps.push(json!({"tripId":leg["tripId"],"mode":"board","title":format!("Board {line}"),"detail":format!("Towards {} · {}",leg["destination"].as_str().unwrap_or(to),leg["operator"].as_str().unwrap_or("Bus")),"point":leg["from"],"action":"I'm on board","at":leg["start"]}));
  steps.push(json!({"boardingPoint":leg["from"],"tripId":leg["tripId"],"mode":"ride","title":format!("Ride to {to}"),"detail":format!("Scheduled arrival {}",leg["arrive"].as_str().unwrap_or("unknown")),"point":leg["to"],"action":"I've got off","at":leg["end"]}));
 }
 let title=d["to"]["title"].as_str().unwrap_or("your destination");
 steps.push(json!({"mode":"walk","title":format!("Walk to {title}"),"detail":"Follow the walking segment on the map","point":d["to"],"action":"I've arrived","at":route["end"]}));
 json!(steps)
}

pub fn status(d:&Value)->Value {
 let s=&d["step"];let number=|v:&Value|v.as_i64().or_else(||v.as_f64().map(|n|n as i64)).or_else(||v.as_str()?.parse().ok());let now=number(&d["now"]).unwrap_or(0);
 let buses=d["buses"].as_array();
 let mut matches:Vec<_>=buses.into_iter().flatten().filter(|b|{
  let trip=b.get("trip").unwrap_or(b);
  s["tripId"].as_str().is_some_and(|id|trip["tripId"]==id)
 }).collect();
 matches.sort_by_key(|b|{let trip=b.get("trip").unwrap_or(b);std::cmp::Reverse(number(&trip["lastSeenAtTelemetrySource"]).unwrap_or(0))});
 let bus=matches.first().map(|b|b.get("trip").unwrap_or(b));
 let fresh=bus.filter(|b| number(&b["lastSeenAtTelemetrySource"]).is_some_and(|t| now-t<90000 && now>=t-10000));
 let user=&d["position"];
 let has_user=user["lat"].is_number()&&user["lng"].is_number()&&user["accuracy"].as_f64().unwrap_or(999.)<=100.&&number(&user["time"]).is_some_and(|t|now-t<30000);
 let riding=s["mode"]=="ride";
 let (lat,lng,source)=if has_user {(user["lat"].as_f64(),user["lng"].as_f64(),"Your location")}else if let Some(b)=fresh{(b["latitude"].as_f64().or_else(||b["latitude"].as_str()?.parse().ok()),b["longitude"].as_f64().or_else(||b["longitude"].as_str()?.parse().ok()),if b["positionEstimate"]==true{"Timetable estimate"}else{"Live bus"})}else{(None,None,"Schedule")};
 let point=&s["point"];
 let distance=lat.zip(lng).and_then(|(a,b)|Some(111195.*((a-point["lat"].as_f64()?).powi(2)+((b-point["lng"].as_f64()?)*a.to_radians().cos()).powi(2)).sqrt()));
 let near=distance.is_some_and(|m|m<180.);
 let hint=if source=="Schedule" {"Live location unavailable · follow scheduled times and confirm your stop".to_owned()}else if !has_user&&!riding{format!("{source} · tracking your bus; confirm when you reach the boarding stop")}else if near&&riding{"Your alighting stop is close · check its name before getting off".to_owned()}else if near{"You are close to this step's destination".to_owned()}else{format!("{source} · {} m to {}",distance.unwrap_or(0.).round(),if riding{"your alighting stop"}else{"this stop"})};
 json!({"hint":hint,"source":source,"near":near,"distance":distance,"alert":near&&riding})
}

#[test]
fn fallback_uses_only_the_matching_fresh_bus() {
 let mut d=json!({"step":{"mode":"ride","tripId":"mine","point":{"lat":57.48,"lng":-4.22}},"now":100000,"buses":[{"tripId":"other","latitude":57.48,"longitude":-4.22,"lastSeenAtTelemetrySource":99000},{"tripId":"mine","latitude":57.481,"longitude":-4.22,"lastSeenAtTelemetrySource":99000}]});
 assert_eq!(status(&d)["source"],"Live bus");
 assert_eq!(status(&d)["alert"],true);
 d["buses"][1]["positionEstimate"]=json!(true);
 assert_eq!(status(&d)["source"],"Timetable estimate");
 d["now"]=json!(300000);
 assert_eq!(status(&d)["source"],"Schedule");
}
