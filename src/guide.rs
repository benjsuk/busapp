//! Shared active journey instructions for native and web clients.
use serde_json::{json,Value};
pub fn steps(d:&Value)->Value {
 let route=&d["route"];let mut steps=vec![];
 for leg in route["legs"].as_array().into_iter().flatten(){
  let line=leg["line"].as_str().unwrap_or("Bus");
  let from=leg["from"]["title"].as_str().unwrap_or("Boarding stop");
  let to=leg["to"]["title"].as_str().unwrap_or("Destination stop");
  steps.push(json!({"mode":"walk","title":format!("Walk to {from}"),"detail":format!("Take {line} at {}",leg["depart"].as_str().unwrap_or("the scheduled time")),"point":leg["from"],"action":"I'm at the stop","at":leg["start"]}));
  steps.push(json!({"mode":"board","title":format!("Board {line}"),"detail":format!("Towards {} · {}",leg["destination"].as_str().unwrap_or(to),leg["operator"].as_str().unwrap_or("Bus")),"point":leg["from"],"action":"I'm on board","at":leg["start"]}));
  steps.push(json!({"mode":"ride","title":format!("Ride to {to}"),"detail":format!("Scheduled arrival {}",leg["arrive"].as_str().unwrap_or("unknown")),"point":leg["to"],"action":"I've got off","at":leg["end"]}));
 }
 let title=d["to"]["title"].as_str().unwrap_or("your destination");
 steps.push(json!({"mode":"walk","title":format!("Walk to {title}"),"detail":"Follow the walking segment on the map","point":d["to"],"action":"I've arrived","at":route["end"]}));
 json!(steps)
}
