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
if ($LASTEXITCODE -ne 1 -or $read.error.code -ne 'denied' -or $read.plan) { throw 'Plan visible after revocation' }
$asset = & $agent read_asset (@{asset_id=$assets.asset_id}|ConvertTo-Json -Compress) | ConvertFrom-Json
if ($LASTEXITCODE -ne 1 -or $asset.error.code -ne 'not_found' -or $asset.untrusted_content) { throw 'Asset visible after revocation' }
$paths = @($draft,$env:WORKBENCH_AGENT,"$vault\review.agent.sqlite3")
foreach ($path in $paths) { if (![IO.File]::ReadAllBytes($path).Length) { throw 'Operator read failed' } }
# Both denials must exit 1. Consume the expected CLI result before the runner checks it.
$global:LASTEXITCODE = 0
# Check DACL enforcement under an actual second Windows account with an independent Windows logon token.
$name = 'wb' + [guid]::NewGuid().ToString('N').Substring(0,12)
$password = ConvertTo-SecureString ([guid]::NewGuid().ToString('N')+'!aA9') -AsPlainText -Force
$user = New-LocalUser -Name $name -Password $password
try {
    if ($user.SID.Value -notin (Get-LocalGroupMember -SID 'S-1-5-32-545').SID.Value) {
        Add-LocalGroupMember -SID 'S-1-5-32-545' -Member $user
    }
    Add-Type -TypeDefinition @'
using System;
using System.IO;
using System.ComponentModel;
using System.Runtime.InteropServices;
using System.Security.Principal;
using Microsoft.Win32.SafeHandles;
public static class RestrictedProbe {
    [DllImport("advapi32.dll", CharSet=CharSet.Unicode, SetLastError=true)]
    private static extern bool LogonUser(string name, string domain, string password,
        int logonType, int provider, out SafeAccessTokenHandle token);
    public static void Check(string name, string password, string sid, string control, string[] paths) {
        SafeAccessTokenHandle token;
        if (!LogonUser(name, ".", password, 2, 0, out token))
            throw new Win32Exception(Marshal.GetLastWin32Error());
        using (token) {
            WindowsIdentity.RunImpersonated(token, () => {
                using (var current = WindowsIdentity.GetCurrent()) {
                    if (current.User.Value != sid) throw new Exception("Unexpected account");
                }
                if (File.ReadAllText(control) != "public") throw new Exception("Control failed");
                foreach (string file in paths) {
                    try { File.ReadAllBytes(file); }
                    catch (UnauthorizedAccessException) { continue; }
                    throw new Exception("Unexpected restricted read");
                }
            });
        }
    }
}
'@
    $credentials = [pscredential]::new($name,$password)
    [RestrictedProbe]::Check($name,$credentials.GetNetworkCredential().Password,$user.SID.Value,"$base\control",$paths)
    Write-Output 'Verified source revocation, operator reads and independent Windows SID denied draft, configuration and SQLite access. Public control readable.'
} finally {
    Remove-LocalUser -SID $user.SID
}
