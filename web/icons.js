const symbols={
 santa_hat: 'M4 17Q4 15 6 15H18Q20 15 20 17V19Q20 21 18 21H6Q4 21 4 19ZM6 15L11 6Q13 3 16 4T18 8Q18 10 16 10Q14 10 14 8Q14 7 15 7L18 15',
 bus:'M5 17V6Q5 3 12 3T19 6V17Q19 19 17 19H7Q5 19 5 17ZM5 12H19M8 16H9M15 16H16M7 19V21M17 19V21',
 stop:'M12 13V22M7 22H17M6 3H18V13H6ZM9 8H15',
 location:'M12 2V5M12 19V22M2 12H5M19 12H22M20 12A8 8 0 1 1 4 12A8 8 0 1 1 20 12M14 12A2 2 0 1 1 10 12A2 2 0 1 1 14 12',
 clock:'M21 12A9 9 0 1 1 3 12A9 9 0 1 1 21 12M12 7V12L16 14',
 minus:'M6 12H18',
 arrow:'M9 6L15 12L9 18',back:'M15 6L9 12L15 18',close:'M6 6L18 18M6 18L18 6',
 route:'M5 17A2 2 0 1 0 5 21A2 2 0 1 0 5 17M19 3A2 2 0 1 0 19 7A2 2 0 1 0 19 3M7 19H16A3.5 3.5 0 0 0 16 12H8A3.5 3.5 0 0 1 8 5H17'
};
function icon(name){
 const now=new Date();
 if(name==='bus' && now.getMonth()===11 && (now.getDate()===24 || now.getDate()===25))name='santa_hat';
 const svg=document.createElementNS('http://www.w3.org/2000/svg','svg');
 svg.setAttribute('viewBox','0 0 24 24');svg.setAttribute('aria-hidden','true');
 svg.innerHTML='<path d="'+symbols[name]+'" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/>';
 return svg;
}
const serviceColours=new Map(),serviceText=new Map();
let resolveColour=()=> '#c92b38',resolveText=()=> '#fff';
let routePalette={walk:'#526b80',stale:'#68727c',local:'#ffae00',localText:'#172c42',outline:'#805000'};
function configureColours(resolve,palette,foreground){resolveColour=resolve;resolveText=foreground;routePalette=palette;serviceColours.clear();serviceText.clear()}
function colour(line,operator){
 if(operator==='Highland Council')return '#ffffff';
 if(operator==='Scottish Citylink')return routePalette.citylink||'#87cefa';
 if(operator==='First Bus')return routePalette.firstBus||'#7838aa';
 if(operator==='FlixBus')return routePalette.flixbus||'#a9e83b';
 if(operator==='Lothian Buses')return routePalette.lothian||'#8b1828';
 if(!serviceColours.has(line))serviceColours.set(line,resolveColour(line));
 return serviceColours.get(line);
}
function colourText(line,operator){if(operator==='Highland Council')return '#000000';if(operator==='Scottish Citylink'||operator==='FlixBus')return routePalette.localText;if(operator==='First Bus'||operator==='Lothian Buses')return '#fff';if(!serviceText.has(line))serviceText.set(line,resolveText(line));return serviceText.get(line)}
const operatorColourKeys=new Map([
 ['Stagecoach','stagecoach'],['Ember','ember'],['Highland Council','highland'],
 ['Scottish Citylink','citylink'],['First Bus','first'],['FlixBus','flixbus'],['Lothian Buses','lothian']
]);
function operatorBrand(operator){
 const name=operator?.trim()||'';
 // The Stagecoach live feed omits its operator field. Other integrated feeds supply theirs.
 return !name||/^stagecoach/i.test(name)?'Stagecoach':name;
}
let personalPalette={};
function applyPersonalPalette(){
 const palette=window.webkit?.messageHandlers?.busmapSupporter?window.busmapPersonalRoutePalette:null;
 const root=document.documentElement.style;
 personalPalette={};
 for(const [name,key] of operatorColourKeys){
  const pair=palette?.[name];
  for(const channel of ['background','foreground']){
   const property='--bus-'+key+'-'+channel;
   if(typeof pair?.[channel]==='string'&&/^#[0-9a-f]{6}$/i.test(pair[channel]))root.setProperty(property,pair[channel]);
   else root.removeProperty(property);
  }
  if(typeof pair?.background==='string'&&/^#[0-9a-f]{6}$/i.test(pair.background))personalPalette[name]=pair.background;
 }
}
function serviceBadgePalette(line,operator){
 const key=operatorColourKeys.get(operatorBrand(operator));
 const background=colour(line,operator),foreground=colourText(line,operator);
 return key?[`var(--bus-${key}-background,${background})`,`var(--bus-${key}-foreground,${foreground})`]:[background,foreground];
}
function styleServiceBadge(node,line,operator){
 const [background,foreground]=serviceBadgePalette(line,operator);
 node.style.backgroundColor=background;
 node.style.color=foreground;
}
function routeInk(line,operator){
 return personalPalette[operatorBrand(operator)]||(operator==='Highland Council'?'#000000':colour(line,operator));
}
Object.assign(symbols,{
 share:'M12 16V3M7 8L12 3L17 8M5 13V21H19V13',
 list:'M4 6H5M9 6H21M4 12H5M9 12H21M4 18H5M9 18H21',
 map:'M3 5L9 3L15 5L21 3V19L15 21L9 19L3 21ZM9 3V19M15 5V21',
 heart:'M12 21L4 13C-3 5 7 0 12 7C17 0 27 5 20 13Z',
 settings:'M3 6H10M15 6H21M3 17H5M10 17H21M15 6A2.5 2.5 0 1 1 10 6A2.5 2.5 0 1 1 15 6M10 17A2.5 2.5 0 1 1 5 17A2.5 2.5 0 1 1 10 17',
 pin:'M12 22C9 18 4 13 4 9A8 8 0 0 1 20 9C20 13 15 18 12 22ZM15 9A3 3 0 1 1 9 9A3 3 0 1 1 15 9',
 swap:'M7 20V4L3 8M7 4L11 8M17 4V20L13 16M17 20L21 16',
 plus:'M12 4V20M4 12H20',check:'M4 12L9 17L20 6',
 walk:'M15 4A1.5 1.5 0 1 1 12 4A1.5 1.5 0 1 1 15 4M5 12L7 9L12 7L16 12H20M12 7L10 14L15 17L16 22M10 14L8 18L4 21',
 bin:'M4 6H20M6 6L7 21H17L18 6M9 6V3H15V6M10 10V17M14 10V17',
 search:'M17 10A7 7 0 1 1 3 10A7 7 0 1 1 17 10M15 15L21 21',
 flag:'M5 21V3M5 4H19L15 9L19 14H5'
});
