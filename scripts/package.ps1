$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.IO.Compression.FileSystem

# 검증한 공식 XQ 배포 파일만 재사용한다. 대국 중에는 네트워크를 사용하지 않는다.
function Get-FairyAsset([string]$Name, [string]$Uri, [string]$Sha256) {
    $path = Join-Path $cache $Name
    if (-not (Test-Path -LiteralPath $path -PathType Leaf)) {
        Invoke-WebRequest -Uri $Uri -OutFile $path -UseBasicParsing
    }
    if ((Get-FileHash -LiteralPath $path -Algorithm SHA256).Hash -ne $Sha256) {
        throw "공식 파일과 해시가 다릅니다. 캐시를 확인하세요. $path"
    }
}

$previousEngineDir = $env:MARU_ENGINE_DIR
$previousFlags = $env:CARGO_ENCODED_RUSTFLAGS
Push-Location -LiteralPath (Split-Path -Parent $PSScriptRoot)
try {
    $tag = 'fairy_sf_14_0_1_xq'
    $project = 'fairy-stockfish/Fairy-Stockfish'
    $release = "https://github.com/$project/releases/download/$tag"
    $cache = (New-Item -ItemType Directory -Path "target/portable/$tag" -Force).FullName
    $engine = 'fairy-stockfish-largeboard_x86-64.exe'
    $janggi = 'janggi-85de3dae670a.nnue'
    $xiangqi = 'xiangqi-83f16c17fe26.nnue'
    Get-FairyAsset $engine "$release/$engine" '38C173576C13407B610A03DA8C31144BBDEE9F49D9D789C4E7B681CC18D36221'
    Get-FairyAsset 'source.zip' "https://codeload.github.com/$project/zip/refs/tags/$tag" '6EBC3F9C490A0E7B93B3CCDB9BADDED4B7566A0ECF0E6E265F4AF6DF1AAE00B2'
    Get-FairyAsset $janggi "$release/$janggi" '85DE3DAE670A7571011052C6A1CC93420B9F42F6C14FF558C6A484FB65CB4BE0'
    Get-FairyAsset $xiangqi "$release/$xiangqi" '83F16C17FE266F8D0904CB7CD8997777EE6A618A82B5D7FD32D52F570C760A25'
    $source = [IO.Compression.ZipFile]::OpenRead((Join-Path $cache 'source.zip'))
    try {
        foreach ($file in 'Copying.txt', 'AUTHORS') {
            $entry = $source.GetEntry("Fairy-Stockfish-$tag/$file")
            $dest = Join-Path $cache $file
            [IO.Compression.ZipFileExtensions]::ExtractToFile($entry, $dest, $true)
        }
    }
    finally {
        $source.Dispose()
    }

    $env:MARU_ENGINE_DIR = $cache
    cargo test --locked --features embedded-engine
    if ($LASTEXITCODE -ne 0) { throw '테스트에 실패했습니다.' }
    # 의존성의 오류 메시지에도 개인 홈과 프로젝트의 절대 경로가 남지 않게 한다.
    $flags = @("--remap-path-prefix=$HOME=/user", "--remap-path-prefix=$((Get-Location).Path)=/app")
    if ($previousFlags) { $flags += $previousFlags }
    $env:CARGO_ENCODED_RUSTFLAGS = $flags -join [char]31
    # 새 PC에서 별도 Visual C++ 런타임 설치가 필요 없도록 정적으로 연결한다.
    cargo rustc --release --locked --features embedded-engine --bin fresh-jangi -- -C target-feature=+crt-static
    if ($LASTEXITCODE -ne 0) { throw '빌드에 실패했습니다.' }

    $outputDir = (New-Item -ItemType Directory -Path 'output' -Force).FullName
    $destination = Join-Path $outputDir '장기마루.exe'
    $id = [guid]::NewGuid().ToString('N')
    $stage = Join-Path $cache "stage-$id.exe"
    $built = 'target/release/fresh-jangi.exe'
    Copy-Item -LiteralPath $built -Destination $stage
    if ((Get-FileHash -LiteralPath $built).Hash -ne (Get-FileHash -LiteralPath $stage).Hash) {
        throw '실행 파일을 복사하는 중 파일 내용이 변경되었습니다.'
    }
    # 기존 대국을 닫지 않고 실행 파일을 교체하며 이전 파일은 빌드 폴더에 보관한다.
    if (Test-Path -LiteralPath $destination -PathType Leaf) {
        [IO.File]::Replace($stage, $destination, (Join-Path $cache "previous-$id.exe"))
    }
    else {
        [IO.File]::Move($stage, $destination)
    }
    Get-Item -LiteralPath $destination | Select-Object FullName, Length
}
finally {
    $env:CARGO_ENCODED_RUSTFLAGS = $previousFlags
    $env:MARU_ENGINE_DIR = $previousEngineDir
    Pop-Location
}
