# Pin every file of the vendored engine source. Run after reviewing a change
# under third_party/obscura. The staged source review compares against this.
$ErrorActionPreference='Stop'
$root=[IO.Path]::GetFullPath((Join-Path $PSScriptRoot '..\..\third_party\obscura'))
$lines=Get-ChildItem -LiteralPath $root -Recurse -File -Force |
    Where-Object { $_.FullName.Substring($root.Length+1).Split([IO.Path]::DirectorySeparatorChar)[0] -ne 'target' } |
    ForEach-Object {
        $name=$_.FullName.Substring($root.Length+1).Replace('\','/')
        (Get-FileHash -Algorithm SHA256 -LiteralPath $_.FullName).Hash.ToLowerInvariant()+'  '+$name
    } | Sort-Object { $_.Substring(66) } -Culture ''
[IO.File]::WriteAllText("$root.sha256",(($lines -join "`n")+"`n"),[Text.UTF8Encoding]::new($false))
Write-Output "Pinned $($lines.Count) files"
