#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
use std::{process::Command, time::Duration};
use std::os::windows::process::CommandExt;
use sysinfo::{System, Disks};
slint::include_modules!();
fn ps(script: &str) -> Result<String,String> {
 let out=Command::new("powershell.exe").args(["-NoProfile","-NonInteractive","-Command",script]).creation_flags(0x08000000).output().map_err(|e|e.to_string())?;
 if out.status.success(){Ok(String::from_utf8_lossy(&out.stdout).trim().to_owned())}else{Err(String::from_utf8_lossy(&out.stderr).into_owned())}
}
const BOOST:&str=r#"
$ErrorActionPreference='Stop'
$dir=Join-Path $env:LOCALAPPDATA 'PCOptimizer'; New-Item -ItemType Directory -Force $dir | Out-Null
$file=Join-Path $dir 'backup.json'
$items=@(@{p='HKCU:\Software\Microsoft\GameBar';n='AutoGameModeEnabled';v=1},@{p='HKCU:\System\GameConfigStore';n='GameDVR_Enabled';v=0},@{p='HKCU:\Software\Microsoft\Windows\CurrentVersion\GameDVR';n='AppCaptureEnabled';v=0})
if (!(Test-Path $file)) {
 $backup=@(foreach($i in $items){$k=Get-Item -LiteralPath $i.p -ErrorAction SilentlyContinue; $exists=($null -ne $k -and $k.GetValueNames() -contains $i.n); @{p=$i.p;n=$i.n;exists=$exists;value=$(if($exists){$k.GetValue($i.n)});kind=$(if($exists){$k.GetValueKind($i.n).ToString()})}})
 ConvertTo-Json -InputObject $backup -Depth 5 | Set-Content -LiteralPath $file -Encoding UTF8
}
foreach($i in $items){New-Item -Path $i.p -Force | Out-Null; New-ItemProperty -LiteralPath $i.p -Name $i.n -Value $i.v -PropertyType DWord -Force | Out-Null}
"#;
const RESTORE:&str=r#"
$ErrorActionPreference='Stop'; $file=Join-Path $env:LOCALAPPDATA 'PCOptimizer\backup.json'
if (!(Test-Path $file)){throw 'No backup found'}
foreach($i in (Get-Content -Raw -LiteralPath $file | ConvertFrom-Json)){
 if($i.exists){New-Item -Path $i.p -Force | Out-Null; New-ItemProperty -LiteralPath $i.p -Name $i.n -Value $i.value -PropertyType $i.kind -Force | Out-Null}
 else {if(Test-Path $i.p){Remove-ItemProperty -LiteralPath $i.p -Name $i.n -ErrorAction SilentlyContinue}}
}
Remove-Item -LiteralPath $file
"#;
fn main()->Result<(),slint::PlatformError>{
 let ui=MainWindow::new()?;
 let mut sys=System::new_all(); let mut disks=Disks::new_with_refreshed_list();
 let weak=ui.as_weak(); let timer=slint::Timer::default();
 timer.start(slint::TimerMode::Repeated,Duration::from_secs(2),move||{
 if let Some(u)=weak.upgrade(){sys.refresh_cpu_usage();sys.refresh_memory();disks.refresh(true);
 let total=sys.total_memory(); let used=sys.used_memory(); u.set_cpu(sys.global_cpu_usage().round() as i32);u.set_ram((used.saturating_mul(100)/total.max(1)) as i32);
 u.set_memory(format!("{:.1} / {:.1} ГБ",used as f64/1073741824.,total as f64/1073741824.).into());
 if let Some(d)=disks.iter().find(|d|d.mount_point().to_string_lossy().starts_with("C:")){u.set_disk(((d.total_space().saturating_sub(d.available_space())).saturating_mul(100)/d.total_space().max(1)) as i32);}
 u.set_hardware(format!("{} • {:.1} ГБ ОЗУ • Windows",sys.cpus().first().map(|c|c.brand()).unwrap_or("CPU"),total as f64/1073741824.).into());}
 });
 let weak=ui.as_weak(); ui.on_action(move|action|{
 let Some(u)=weak.upgrade() else{return}; if u.get_busy(){return} u.set_busy(true);u.set_status("Выполняется…".into());let weak=weak.clone();let action=action.to_string();
 std::thread::spawn(move||{let result=match action.as_str(){
 "boost"=>ps(BOOST).map(|_|"Настройки применены. Может потребоваться повторный вход в Windows.".to_owned()),
 "restore"=>ps(RESTORE).map(|_|"Настройки восстановлены.".to_owned()),
 "processes"=>{let s=System::new_all();let mut p:Vec<_>=s.processes().values().collect();p.sort_by_key(|p|std::cmp::Reverse(p.memory()));Ok(p.iter().take(15).map(|p|format!("{} — {:.0} МБ",p.name().to_string_lossy(),p.memory() as f64/1048576.)).collect::<Vec<_>>().join("\n"))},
 "clean"=>ps("Start-Process 'ms-settings:storagesense'"),"startup"=>ps("Start-Process 'ms-settings:startupapps'"),"services"=>ps("Start-Process services.msc"),"game"=>ps("Start-Process 'ms-settings:gaming-gamemode'"),"power"=>ps("Start-Process 'ms-settings:powersleep'"),_=>Err("Unknown action".into())};
 let _=slint::invoke_from_event_loop(move||{if let Some(u)=weak.upgrade(){u.set_busy(false);match result{Ok(s)=>{u.set_status(if action=="processes"||s.is_empty(){"Готово".into()}else{s.clone().into()});u.set_report(s.into());},Err(e)=>{u.set_status("Ошибка выполнения".into());u.set_report(e.into());}}}});
 });});ui.run()
}
