// In-memory D1 contract used by API and browser integration checks.
export function sharedStore(){
 const rows=new Map();
 return {rows,prepare(sql){return {bind(...args){return {async first(){const row=rows.get(args[0]);return row&&row.expires>args[1]?{payload:row.payload}:null},async run(){if(sql.startsWith('DELETE')){let n=0;for(const [id,row] of rows)if(row.expires<=args[0]&&n++<100)rows.delete(id)}else rows.set(args[0],{payload:args[1],expires:args[2]});return {success:true}}}}}},async batch(statements){return Promise.all(statements.map(s=>s.run()))}};
}
