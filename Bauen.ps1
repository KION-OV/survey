# Optionale Abkuerzung fuer PowerShell und Cargo. Aendert keine Benutzereinstellungen.
[CmdletBinding()]
param(
    [ValidateSet('start','test','check','build','release','format')][string]$Aktion='start',
    [string]$Werkzeuge=$env:KIONOV_RUST_TOOLS,
    [switch]$Offline,
    [string[]]$Optionen=@()
)
$ErrorActionPreference='Stop'
$namen=@('PATH','RUSTUP_TOOLCHAIN','CARGO_NET_OFFLINE','CC_x86_64_pc_windows_gnu','AR_x86_64_pc_windows_gnu','ZIG_GLOBAL_CACHE_DIR','ZIG_LOCAL_CACHE_DIR')
$vorher=@{}
foreach($name in $namen){$vorher[$name]=[Environment]::GetEnvironmentVariable($name,'Process')}
Push-Location -LiteralPath $PSScriptRoot
try {
    if($Offline){$env:CARGO_NET_OFFLINE='true'}
    if(Test-Path -LiteralPath "$HOME\.cargo\bin\cargo.exe"){$env:PATH="$HOME\.cargo\bin;$env:PATH"}
    if($Werkzeuge){
        $w=(Resolve-Path -LiteralPath $Werkzeuge).Path
        $env:RUSTUP_TOOLCHAIN='stable-x86_64-pc-windows-gnu'
        $sysroot=rustc --print sysroot
        if($LASTEXITCODE -ne 0){throw 'Windows-GNU-Toolchain fehlt.'}
        $llvm=Join-Path $sysroot 'lib\rustlib\x86_64-pc-windows-gnu\bin\self-contained'
        foreach($file in @('kplan-cc.exe','kplan-ar.exe','zig\ziglang\zig.exe','ucrt64\bin\as.exe','ucrt64\bin\dlltool.exe')){
            if(!(Test-Path -LiteralPath (Join-Path $w $file))){throw "Werkzeug fehlt: $file"}
        }
        $env:PATH="$w;$w\ucrt64\bin;$llvm;$env:PATH"
        $ziel=if($env:CARGO_TARGET_DIR){$env:CARGO_TARGET_DIR}else{Join-Path $PSScriptRoot 'target'}
        if(!$env:ZIG_GLOBAL_CACHE_DIR){$env:ZIG_GLOBAL_CACHE_DIR=Join-Path $ziel 'zig-global'}
        if(!$env:ZIG_LOCAL_CACHE_DIR){$env:ZIG_LOCAL_CACHE_DIR=Join-Path $ziel 'zig-local'}
        $env:CC_x86_64_pc_windows_gnu='kplan-cc.exe'
        $env:AR_x86_64_pc_windows_gnu='kplan-ar.exe'
    }
    switch ($Aktion) {
        'start' {cargo run --locked -- @Optionen}
        'test' {cargo test --locked}
        'check' {cargo check --locked}
        'build' {cargo build --locked}
        'release' {cargo build --locked --release}
        'format' {cargo fmt --all -- --check}
    }
    if ($LASTEXITCODE -ne 0) {throw "Cargo meldet Fehler $LASTEXITCODE"}
} finally {
    foreach ($name in $namen){[Environment]::SetEnvironmentVariable($name,$vorher[$name],'Process')}
    Pop-Location
}
