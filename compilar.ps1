# Gera a versão para distribuir, sem o nome do usuário nem os caminhos deste PC dentro do programa.
$ErrorActionPreference = 'Stop'
$u = $env:USERPROFILE
# crt-static: o programa abre em qualquer Windows, sem precisar instalar o Visual C++.
$env:CARGO_ENCODED_RUSTFLAGS = @(
    "-Ctarget-feature=+crt-static"
    "--remap-path-prefix=$u=casa"
    "--remap-path-prefix=$PSScriptRoot=lume"
    "--remap-path-prefix=$u\.cargo=cargo"
    "--remap-path-prefix=$u\.rustup=rustup"
) -join [char]0x1f
Push-Location $PSScriptRoot
try { cargo build --release --bin Lume --target-dir target/rel; if ($LASTEXITCODE) { exit 1 } } finally { Pop-Location }
$exe = "$PSScriptRoot\target\rel\release\Lume.exe"
$bytes = [IO.File]::ReadAllBytes($exe)
$name = Split-Path $u -Leaf
foreach ($e in [Text.Encoding]::GetEncoding(28591), [Text.Encoding]::Unicode) {
    foreach ($skip in 0, 1) {
        if ($e.GetString($bytes, $skip, $bytes.Length - $skip).IndexOf($name, [StringComparison]::OrdinalIgnoreCase) -ge 0) { Write-Host "ATENCAO: o nome do usuario esta no programa."; exit 1 }
    }
}
Write-Host "Pronto: $exe"
