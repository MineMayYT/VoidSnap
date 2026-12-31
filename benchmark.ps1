$ErrorActionPreference='Stop'
$root=Split-Path -Parent $MyInvocation.MyCommand.Path
if($args.Count){$root=$args[0]}
if(Get-Process VoidSnap,VoidSnapEngine -ErrorAction SilentlyContinue){throw 'Exit VoidSnap first'}
Add-Type -TypeDefinition @"
using System;
using System.Runtime.InteropServices;
public class SnapTest {
[DllImport("user32.dll",CharSet=CharSet.Unicode)] public static extern IntPtr FindWindow(string cls,string title);
[DllImport("user32.dll")] public static extern bool PostMessage(IntPtr h,int m,IntPtr w,IntPtr l);
[DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h);
}
"@
function Measure-Tree([int]$procId){
 $gpu=Get-CimInstance Win32_PerfFormattedData_GPUPerformanceCounters_GPUProcessMemory -ErrorAction SilentlyContinue
 $all=Get-CimInstance Win32_Process
 $ids=@($procId)
 for($i=0;$i -lt $ids.Count;$i++){
  $n=$ids[$i]
  $ids+=@($all|Where-Object ParentProcessId -eq $n|Select-Object -ExpandProperty ProcessId)
  $p=Get-Process -Id $n -ErrorAction SilentlyContinue
  if(!$p){continue}
  $mem=@($gpu | Where-Object Name -Like "pid_$($n)_*")
  [pscustomobject]@{Name=$p.Name;Pid=$p.Id;Private=$p.PrivateMemorySize64;Working=$p.WorkingSet64;GpuRows=$mem.Count;GpuDedicated=($mem|Measure-Object -Property DedicatedUsage -Sum).Sum;GpuShared=($mem|Measure-Object -Property SharedUsage -Sum).Sum}
 }
}
$p=Start-Process -FilePath "$root\VoidSnap.exe" -ArgumentList tray -WindowStyle Hidden -PassThru
try{
 Start-Sleep -Seconds 2
 $tray=[SnapTest]::FindWindow('VoidSnap.Resident','VoidSnap')
 if($tray -eq [IntPtr]::Zero){throw 'Tray unavailable'}
 $p.Refresh();$t=$p.TotalProcessorTime
 $timer=[Diagnostics.Stopwatch]::StartNew()
 Start-Sleep -Seconds 5
 $p.Refresh();$dt=$timer.Elapsed.TotalSeconds
 [pscustomobject]@{CpuMilliseconds=($p.TotalProcessorTime-$t).TotalMilliseconds;SampleSeconds=$dt;Idle=@(Measure-Tree $p.Id)}|ConvertTo-Json
 $timer.Restart()
 [void][SnapTest]::PostMessage($tray,786,1,0)
 do{$h=[SnapTest]::FindWindow('VoidSnap.Selection','VoidSnap');if([SnapTest]::IsWindowVisible($h)){break};Start-Sleep -Milliseconds 1}while($timer.ElapsedMilliseconds -lt 6000)
 if($h -eq [IntPtr]::Zero){throw 'No overlay'}
 $elapsed=$timer.Elapsed.TotalMilliseconds
 Start-Sleep -Milliseconds 400
 [pscustomobject]@{MessageToVisibleMs=$elapsed;Selection=@(Measure-Tree $p.Id)}|ConvertTo-Json
 [void][SnapTest]::PostMessage($h,16,0,0)
 Start-Sleep -Seconds 1
 [pscustomobject]@{After=@(Measure-Tree $p.Id)}|ConvertTo-Json
} finally {
if($h -and $h -ne [IntPtr]::Zero){[void][SnapTest]::PostMessage($h,16,0,0)}
if(!$p.HasExited){[void][SnapTest]::PostMessage($tray,16,0,0)}
}
