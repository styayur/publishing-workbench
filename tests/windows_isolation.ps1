# Disposable Windows CI runner only. No repository or account data enters the fixture.
$ErrorActionPreference = 'Stop'
if ($env:RUNNER_KIND -ne 'github-hosted' -or !$IsWindows) { throw 'Hosted Windows runner required' }
$base = Join-Path $env:PUBLIC ("workbench-" + [guid]::NewGuid())
$vault = Join-Path $base 'operator'
$content = Join-Path $vault 'content'
New-Item -ItemType Directory -Path "$content\drafts\posts" -Force | Out-Null
$operator = [Security.Principal.WindowsIdentity]::GetCurrent().User.Value
icacls $base /grant '*S-1-5-32-545:(OI)(CI)RX' | Out-Null
if ($LASTEXITCODE) { throw 'Cannot grant public control read' }
icacls $vault /inheritance:r /grant:r "*$($operator):(OI)(CI)F" '*S-1-5-18:(OI)(CI)F' | Out-Null
if ($LASTEXITCODE) { throw 'Cannot protect journal' }
$env:WORKBENCH_AGENT = Join-Path $vault 'review.json'
@{sources=@{sample=$content}} | ConvertTo-Json | Set-Content $env:WORKBENCH_AGENT -Encoding utf8NoBOM
Set-Content "$base\control" 'public' -NoNewline
$draft = "$content\drafts\posts\sample.md"
$body = "---`nstatus: draft`ntitle: Test`ndate: 2026-12-16`nslug: sample`ndescription: Test`ntags: []`n---`nFixture"
Set-Content $draft $body -Encoding utf8NoBOM -NoNewline
$agent = 'src-tauri\target\debug\workbench-agent.exe'
$assets = & $agent list_assets | ConvertFrom-Json
if (!$assets.asset_id) { throw 'Indexing failed' }
$data = @{source_id='sample';path='drafts/posts/sample.md';version=$assets.version;body=$body+' edited'} | ConvertTo-Json -Compress
$plan = & $agent propose_changes $data | ConvertFrom-Json
if (!$plan.plan_id) { throw 'Proposal failed' }
'{"sources":{}}' | Set-Content $env:WORKBENCH_AGENT -Encoding utf8NoBOM
$read = & $agent inspect_plan (@{plan_id=$plan.plan_id}|ConvertTo-Json -Compress) | ConvertFrom-Json
if ($read.error.code -ne 'denied' -or $read.plan) { throw 'Plan visible after revocation' }
$asset = & $agent read_asset (@{asset_id=$assets.asset_id}|ConvertTo-Json -Compress) | ConvertFrom-Json
if ($asset.error.code -ne 'not_found' -or $asset.untrusted_content) { throw 'Asset visible after revocation' }
$paths = @($draft,$env:WORKBENCH_AGENT,"$vault\review.agent.sqlite3")
foreach ($path in $paths) { if (![IO.File]::ReadAllBytes($path).Length) { throw 'Operator read failed' } }
# Check DACL enforcement under an actual second Windows account in a child process.
$name = 'wb' + [guid]::NewGuid().ToString('N').Substring(0,12)
$password = ConvertTo-SecureString ([guid]::NewGuid().ToString('N')+'!aA9') -AsPlainText -Force
$user = New-LocalUser -Name $name -Password $password
try {
    if ($user.SID.Value -notin (Get-LocalGroupMember -SID 'S-1-5-32-545').SID.Value) {
        Add-LocalGroupMember -SID 'S-1-5-32-545' -Member $user
    }
    $credentials = [pscredential]::new("$env:COMPUTERNAME\$name",$password)
    $probe = @'
$ErrorActionPreference='Stop'
if ([Security.Principal.WindowsIdentity]::GetCurrent().User.Value -ne 'EXPECTED_SID') {exit 2}
if ([IO.File]::ReadAllText('control') -ne 'public') {exit 3}
foreach($file in 'operator\content\drafts\posts\sample.md','operator\review.json','operator\review.agent.sqlite3') {
    try { [void][IO.File]::ReadAllBytes($file); exit 4 }
    catch [System.UnauthorizedAccessException] { continue }
}
exit 0
'@
    $encoded = [Convert]::ToBase64String([Text.Encoding]::Unicode.GetBytes($probe.Replace('EXPECTED_SID',$user.SID.Value)))
    $child = Start-Process -FilePath "$env:SystemRoot\System32\WindowsPowerShell\v1.0\powershell.exe" -Credential $credentials -WorkingDirectory $base -WindowStyle Hidden -Wait -PassThru -ArgumentList '-NoProfile','-NonInteractive','-EncodedCommand',$encoded
    if ($child.ExitCode -ne 0) { throw "Restricted read probe failed ($($child.ExitCode))" }
    Write-Output 'Verified source revocation, operator reads and independent Windows SID denied draft, configuration and SQLite access. Public control readable.'
} finally {
    Remove-LocalUser -SID $user.SID
}
