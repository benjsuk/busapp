//! Shared active journey instructions for native and web clients.
use serde_json::{json,Value};
pub fn steps(d:&Value)->Value {
 let route=&d["route"];let mut steps=vec![];let walk_out=route["walkOut"].as_i64().unwrap_or(0).max(0);
 for (i,leg) in route["legs"].as_array().into_iter().flatten().enumerate(){
  let origin=if i==0{&d["from"]}else{&route["legs"][i-1]["to"]};
  let walk=if i==0{route["walkIn"].as_i64()}else{walk_minutes(origin,&leg["from"])};
  let line=leg["line"].as_str().unwrap_or("Bus");
  let from=leg["from"]["title"].as_str().unwrap_or("Boarding stop");
  let to=leg["to"]["title"].as_str().unwrap_or("Destination stop");
  let depart=leg["depart"].as_str().unwrap_or("the scheduled time");
  let detail=match (leg["start"].as_i64(),walk){ (Some(start),Some(w))=>format!("Catch the {line} at {depart} · leave by {}",crate::planner::clock(start-(w+2)*60000)), _=>format!("Catch the {line} at {depart}")};
  let ride_duration=leg["end"].as_i64().zip(leg["start"].as_i64()).map(|(e,s)|(e-s).max(0)).unwrap_or(0);
  let walk_duration=walk.unwrap_or(0).max(0)*60000;
  steps.push(json!({"routeRef":leg["routeRef"],"arrivalPoint":leg["to"],"arrivalAt":leg["end"],"destination":leg["destination"],"line":leg["line"],"operator":leg["operator"],"tripId":leg["tripId"],"mode":"walk","walkMinutes":walk,"walkOrigin":origin,"duration":walk_duration,"title":format!("Walk to {from}"),"detail":detail,"point":leg["from"],"action":"I'm here","at":leg["start"]}));
  steps.push(json!({"routeRef":leg["routeRef"],"arrivalPoint":leg["to"],"arrivalAt":leg["end"],"destination":leg["destination"],"line":leg["line"],"operator":leg["operator"],"tripId":leg["tripId"],"mode":"board","duration":0,"title":format!("Hop on the {line}"),"detail":format!("Towards {} · {}",leg["destination"].as_str().unwrap_or(to),leg["operator"].as_str().unwrap_or("Bus")),"point":leg["from"],"action":"I'm on","at":leg["start"]}));
  steps.push(json!({"routeRef":leg["routeRef"],"line":leg["line"],"boardingPoint":leg["from"],"destination":leg["destination"],"line":leg["line"],"operator":leg["operator"],"tripId":leg["tripId"],"mode":"ride","duration":ride_duration,"title":format!("On the way to {to}"),"detail":format!("Arriving around {}",leg["arrive"].as_str().unwrap_or("unknown")),"point":leg["to"],"action":"I'm off","at":leg["end"]}));
 }
 let title=d["to"]["title"].as_str().unwrap_or("your destination");
 steps.push(json!({"mode":"walk","title":format!("Last bit to {title}"),"detail":"You're nearly there","point":d["to"],"action":"Made it","at":route["end"],"walkMinutes":walk_out,"duration":walk_out*60000}));
 json!(steps)
}

fn walk_minutes(from:&Value,to:&Value)->Option<i64>{
 let a=from["lat"].as_f64()?;let b=from["lng"].as_f64()?;
 let x=to["lat"].as_f64()?;let y=to["lng"].as_f64()?;
 let metres=111195.*((a-x).powi(2)+((b-y)*a.to_radians().cos()).powi(2)).sqrt();
 Some((metres*1.25/75.).ceil() as i64)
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
 let dist_text=if distance.is_some_and(|m|m>=1000.){format!("{:.1} km",distance.unwrap_or(0.)/1000.)}else{format!("{} m",distance.unwrap_or(0.).round())};
 let hint=if source=="Schedule" {"Live location unavailable · follow scheduled times and confirm your stop".to_owned()}else if !has_user&&!riding{format!("{source} · tracking your bus; confirm when you reach the boarding stop")}else if near&&riding{"Your stop is close · check its name before getting off".to_owned()}else if near{"You are close to this step's destination".to_owned()}else{format!("{source} · {dist_text} to {}",if riding{"your stop"}else{"this stop"})};
 let mut out=json!({"hint":hint,"source":source,"near":near,"distance":distance,"alert":near&&riding,"autoAdvance":false});
 let waiting=s["mode"]=="walk"||s["mode"]=="board";
 let scheduled=if waiting{number(&s["at"])}else{number(&s["arrivalAt"]).or_else(||number(&s["at"]))}.filter(|t|*t>0);
 if let Some(at)=scheduled {
  let delta=fresh.and_then(crate::journey::offset);
  if let Some((ms,_))=delta {out["delayMinutes"]=json!(ms/60000);}
  let expected=if waiting{at}else{at.saturating_add(delta.map_or(0,|(ms,_)|ms))};
  out["etaMinutes"]=json!(((expected-now+59999)/60000).max(0));
  out["etaSource"]=json!(if waiting{"Scheduled"}else{delta.map_or("Scheduled",|(_,kind)|kind)});
  out["arrival"]=json!(crate::planner::clock(expected));
 }
 if s["mode"]=="walk"&&has_user&&distance.is_some_and(|m|m<55.) {out["autoAdvance"]=json!(true);}
 if s["mode"]=="board"&&has_user {
  if let Some(b)=fresh {
   let bus_lat=b["latitude"].as_f64().or_else(||b["latitude"].as_str()?.parse().ok());
   let bus_lng=b["longitude"].as_f64().or_else(||b["longitude"].as_str()?.parse().ok());
   if let (Some(a),Some(z),Some(u),Some(v))=(bus_lat,bus_lng,lat,lng){
    let gap=111195.*((a-u).powi(2)+((z-v)*u.to_radians().cos()).powi(2)).sqrt();
    out["autoAdvance"]=json!(gap<65.&&distance.is_some_and(|m|m>200.)&&user["speed"].as_f64().is_some_and(|v|v>=2.5));
   }
  }
 }
 let mut boarding_at=number(&s["at"]);
 if riding || s["tripId"].is_string() {
  let point=if !riding && s["arrivalPoint"].is_object(){&s["arrivalPoint"]}else{point};
  let mut trip=fresh.cloned().unwrap_or(json!({}));
  if riding && fresh.is_none() && has_user {trip["latitude"]=json!(lat);trip["longitude"]=json!(lng);}
  let journey=if d["xml"].is_string(){crate::journey::route(&json!({"trip":trip,"xml":d["xml"]}))}else if trip["demoCalls"].is_array(){crate::journey::plan(&json!({"trip":trip,"stops":trip["demoCalls"]}))}else{d["journey"].clone()};
  if riding && source!="Schedule" {
   if let (Some(la),Some(lo))=(lat,lng){
    if let Some(points)=journey["line"].as_array().filter(|l|!l.is_empty()){
     let line:Vec<[f64;2]>=points.iter().filter_map(|p|Some([p[0].as_f64()?,p[1].as_f64()?])).collect();
     let along=|lat:f64,lng:f64|->f64{crate::journey::along(&line,lat,lng)};
     let b=s["boardingPoint"].get("lat").and_then(Value::as_f64).zip(s["boardingPoint"].get("lng").and_then(Value::as_f64));
     let a=point.get("lat").and_then(Value::as_f64).zip(point.get("lng").and_then(Value::as_f64));
     if let (Some((bla,blo)),Some((ala,alo)))=(b,a){
      let start=along(bla,blo);let end=along(ala,alo);
      if end>start{out["rideProgress"]=json!(((along(la,lo)-start)/(end-start)).clamp(0.,1.));}
     }
    }
   }
  }
  if let Some(rows)=journey["rows"].as_array().filter(|r|!r.is_empty()) {
   let stop_distance=|r:&Value|->f64{let a=r["point"][0].as_f64().unwrap_or(0.);let b=r["point"][1].as_f64().unwrap_or(0.);111195.*((a-point["lat"].as_f64().unwrap_or(0.)).powi(2)+((b-point["lng"].as_f64().unwrap_or(0.))*a.to_radians().cos()).powi(2)).sqrt()};
   if !riding {
    let target_point=&s["point"];
    if let Some(row)=rows.iter().min_by(|a,b|{let dist=|r:&Value|walk_minutes(&json!({"lat":r["point"][0],"lng":r["point"][1]}),target_point).unwrap_or(i64::MAX);dist(a).cmp(&dist(b))}).filter(|r|walk_minutes(&json!({"lat":r["point"][0],"lng":r["point"][1]}),target_point).is_some_and(|m|m<=2)){
      if let Some(scheduled)=row["scheduled"].as_i64().or_else(||row["expected"].as_i64()){boarding_at=Some(scheduled);}
    }
   }
   let target=rows.iter().enumerate().min_by(|a,b|stop_distance(a.1).total_cmp(&stop_distance(b.1))).filter(|(_,r)|stop_distance(r)<180.).map(|(i,_)|i);
   let next=journey["next"].as_u64().map(|n|n as usize).filter(|n|*n<rows.len());
   if let Some(target)=target {
    let row=&rows[target];out["arrival"]=row["time"].clone();
    if let (Some(scheduled),Some(expected))=(row["scheduled"].as_i64(),row["expected"].as_i64()){out["etaSource"]=json!("Estimated");out["delayMinutes"]=json!((expected-scheduled)/60000);out["etaMinutes"]=json!(((expected-now+59999)/60000).max(0));}
    else if let Some(at)=row["scheduled"].as_i64(){if out["etaSource"].is_null()||out["etaSource"]=="Scheduled"{out["etaSource"]=json!("Scheduled");out["etaMinutes"]=json!(((at-now+59999)/60000).max(0));}}
    if riding && source!="Schedule" {if let Some(next)=next {
     let mut left=target.saturating_sub(next)+usize::from(target>=next);
     out["stopsLeft"]=json!(left);out["nextStop"]=rows[next]["name"].clone();let at_next=lat.zip(lng).is_some_and(|(a,b)|{let u=rows[next]["point"][0].as_f64().unwrap_or(0.);let v=rows[next]["point"][1].as_f64().unwrap_or(0.);111195.*((a-u).powi(2)+((b-v)*a.to_radians().cos()).powi(2)).sqrt()<65.});
     if at_next {left=target.saturating_sub(next);out["stopsLeft"]=json!(left);out["nextStop"]=rows.get(next+1).map(|r|r["name"].clone()).unwrap_or(json!("End of route"));}
     out["currentStop"]=rows[if at_next{next}else{next.saturating_sub(1)}]["name"].clone();
     if let (Some(la),Some(lo))=(lat,lng){
      if next>0{
       let d=|r:&Value|->f64{let a=r["point"][0].as_f64().unwrap_or(0.);let b=r["point"][1].as_f64().unwrap_or(0.);111195.*((a-la).powi(2)+((b-lo)*a.to_radians().cos()).powi(2)).sqrt()};
       let back=d(&rows[next-1]);let ahead=d(&rows[next]);let seg=back+ahead;
       out["stopProgress"]=json!(if seg>0.{(back/seg).clamp(0.,1.)}else{0.});
      }
     }
     let get_off=distance.is_some_and(|m|m<100.)&&next>=target;
     out["getOff"]=json!(get_off);out["alert"]=json!(get_off||left<=1);
     out["headline"]=json!(if get_off {"Get off now".to_owned()}else if next>target{"You have passed your stop".to_owned()}else if left<=1{"Your stop is next".to_owned()}else{format!("{left} stops left")});
     if get_off&&has_user&&user["speed"].as_f64().is_some_and(|v|(0.0..1.5).contains(&v)){
      if let Some(b)=fresh {if let (Some(a),Some(z),Some(u),Some(v))=(b["latitude"].as_f64(),b["longitude"].as_f64(),lat,lng){let gap=111195.*((a-u).powi(2)+((z-v)*u.to_radians().cos()).powi(2)).sqrt();out["autoAdvance"]=json!(gap>55.);}}
     }
    }}
   }
  }
 }
 if s["mode"]=="walk" && s["tripId"].is_string() {
  let planned=number(&s["walkMinutes"]).filter(|n|*n>=0);
  let remaining=if has_user {
   let current=walk_minutes(user,&s["point"]);
   let original=walk_minutes(&s["walkOrigin"],&s["point"]);
   match (current,original,planned){
    (Some(c),Some(o),Some(p)) if o>0=>Some((c as f64*p.max(1) as f64/o as f64).ceil() as i64),
    (Some(c),_,_)=>Some(c),_=>planned
   }
  }else{planned};
  if let (Some(board),Some(walk))=(boarding_at,remaining){
   let live=board.saturating_add(fresh.and_then(crate::journey::offset).map_or(0,|(ms,_)|ms));
   let leave=board-(walk+2)*60000;
   let slack=leave-now;
   let missed=live-now < walk*60000;
   let at_stop=has_user&&distance.is_some_and(|m|m<55.);
   let title=if at_stop{"You're at the stop".to_owned()}else if missed{"You may miss this bus".to_owned()}else if slack<=60000{"Leave now".to_owned()}else{format!("Leave in {} min",(slack+59999)/60000)};
   out["headline"]=json!(title);
   out["leaveAt"]=json!(leave);
   out["missedConnection"]=json!(missed&&!at_stop);
   out["hint"]=json!(format!("{} min walk · bus {} · leave by {}",walk,crate::planner::clock(board),crate::planner::clock(leave)));
  }
 }
 out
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

#[test]
fn riding_counts_stops_and_warns_at_the_destination() {
 let xml="<Placemark><LineString><coordinates>-4.24,57.48 -4.23,57.48 -4.22,57.48</coordinates></LineString></Placemark><Placemark><name>Start</name><description>100000</description><Point><coordinates>-4.24,57.48</coordinates></Point></Placemark><Placemark><name>Middle</name><description>200000</description><Point><coordinates>-4.23,57.48</coordinates></Point></Placemark><Placemark><name>End</name><description>300000</description><Point><coordinates>-4.22,57.48</coordinates></Point></Placemark>";
 let mut d=json!({"step":{"mode":"ride","tripId":"mine","point":{"lat":57.48,"lng":-4.22}},"now":100000,"xml":xml,"buses":[{"tripId":"mine","latitude":57.48,"longitude":-4.23,"lastSeenAtTelemetrySource":99000,"nextStopName":"Middle","aimedNextStopArrivalTime":200000,"expectedNextStopArrivalTime":260000}]});
 let progress=status(&d);assert_eq!(progress["stopsLeft"],1);assert_eq!(progress["nextStop"],"End");assert_eq!(progress["delayMinutes"],1);assert_eq!(progress["etaMinutes"],5);assert_ne!(progress["getOff"],true);assert!(progress["stopProgress"].as_f64().is_some_and(|f|(0.0..=1.0).contains(&f)));
 d["buses"][0]["longitude"]=json!(-4.22);d["buses"][0]["nextStopName"]=json!("End");
 let arrival=status(&d);assert_eq!(arrival["stopsLeft"],0);assert_eq!(arrival["headline"],"Get off now");assert_eq!(arrival["currentStop"],"End");assert_eq!(arrival["autoAdvance"],false);
}

#[test]
fn eta_is_available_before_boarding_and_without_live_data(){
 let mut d=json!({"step":{"mode":"board","tripId":"mine","at":160000,"arrivalAt":400000,"point":{"lat":57.48,"lng":-4.23},"arrivalPoint":{"lat":57.48,"lng":-4.22}},"now":100000});
 assert_eq!(status(&d)["etaMinutes"],1);
 assert_eq!(status(&d)["etaSource"],"Scheduled");
 d["buses"]=json!([{"tripId":"mine","latitude":57.48,"longitude":-4.24,"lastSeenAtTelemetrySource":99000,"delaySeconds":120}]);
 assert_eq!(status(&d)["etaMinutes"],1);
 assert_eq!(status(&d)["etaSource"],"Scheduled");
 assert_eq!(status(&d)["delayMinutes"],2);
}

#[test]
fn walk_guidance_updates_with_delay(){
 let mut d=json!({"step":{"mode":"walk","tripId":"mine","at":1000000,"walkMinutes":5},"now":400000});
 assert_eq!(status(&d)["headline"],"Leave in 3 min");
 d["now"]=json!(800000);assert_eq!(status(&d)["headline"],"You may miss this bus");
 d["buses"]=json!([{"tripId":"mine","lastSeenAtTelemetrySource":800000,"delaySeconds":300}]);
 assert_eq!(status(&d)["headline"],"Leave now");
}

#[test]
fn steps_weight_by_duration(){
 let route=json!({"walkIn":2,"walkOut":1,"end":1000000,"legs":[{"line":"3","operator":"Stagecoach","destination":"City","from":{"title":"Falcon Sq","lat":57.48,"lng":-4.22},"to":{"title":"Culloden","lat":57.48,"lng":-4.05},"start":200000,"end":2000000,"depart":"09:03","arrive":"09:33","routeRef":null,"tripId":"T1"}]});
 let steps=steps(&json!({"route":route,"from":{"title":"Home","lat":57.5,"lng":-4.24},"to":{"title":"Culloden"}}));
 assert_eq!(steps.as_array().unwrap().len(),4);
 assert_eq!(steps[0]["duration"].as_i64(),Some(120000));
 assert_eq!(steps[1]["duration"].as_i64(),Some(0));
 assert_eq!(steps[2]["duration"].as_i64(),Some(1800000));
 assert_eq!(steps[3]["duration"].as_i64(),Some(60000));
}
