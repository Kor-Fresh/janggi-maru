$ErrorActionPreference = 'Stop'

function Invoke-MaruCheck([string]$Exe, [string]$Arguments) {
    $start = [Diagnostics.ProcessStartInfo]::new($Exe, $Arguments)
    $start.WorkingDirectory = $work
    $start.UseShellExecute = $false
    $start.CreateNoWindow = $true
    # 실제 사용자의 캐시와 설치 폴더, 빌드 중 사용한 경로를 검사 프로세스에서 제외한다.
    $start.EnvironmentVariables['LOCALAPPDATA'] = $local
    foreach ($key in 'ProgramFiles', 'ProgramFiles(x86)', 'MARU_ENGINE_DIR') {
        $start.EnvironmentVariables.Remove($key)
    }
    $proc = [Diagnostics.Process]::Start($start)
    try {
        if (-not $proc.WaitForExit(180000)) {
            $proc.Kill()
            throw "검사 시간 초과 $Exe"
        }
        if ($proc.ExitCode -ne 0) { throw "내장 엔진 검사 실패 $Exe, 종료 코드 $($proc.ExitCode)" }
    }
    finally {
        $proc.Dispose()
    }
}

$previousEngineDir = $env:MARU_ENGINE_DIR
Push-Location -LiteralPath (Split-Path -Parent $PSScriptRoot)
try {
    $root = (New-Item -ItemType Directory -Path "target/portable/장기마루 검증 $([guid]::NewGuid().ToString('N'))").FullName
    $dir = (New-Item -ItemType Directory -Path (Join-Path $root '단독 실행')).FullName
    $local = (New-Item -ItemType Directory -Path (Join-Path $root '사용자 캐시')).FullName
    $work = (New-Item -ItemType Directory -Path (Join-Path $root '작업 폴더')).FullName
    $exe = Join-Path $dir '장기마루.exe'
    Copy-Item -LiteralPath 'output/장기마루.exe' -Destination $exe
    Invoke-MaruCheck $exe '--engine-check'
    $engine = Join-Path $local 'fresh-jangi/Engines/14.0.1-XQ/fairy-stockfish-largeboard_x86-64.exe'
    if ((Get-FileHash -LiteralPath $engine -Algorithm SHA256).Hash -ne '38C173576C13407B610A03DA8C31144BBDEE9F49D9D789C4E7B681CC18D36221') {
        throw '추출한 내장 엔진이 공식 XQ 엔진과 다릅니다.'
    }
    if (@(Get-ChildItem -LiteralPath $dir -Force).Count -ne 1) {
        throw '단독 실행 중 실행 파일 옆에 파일이 추가되었습니다.'
    }
    Write-Output '단일 실행 파일의 엔진 동작과 해시 확인 완료'

    $env:MARU_ENGINE_DIR = (Resolve-Path -LiteralPath 'target/portable/fairy_sf_14_0_1_xq').Path
    $artifacts = cargo test --locked --release --features embedded-engine --no-run --message-format=json
    if ($LASTEXITCODE -ne 0) { throw '배포 검사용 실행 파일을 만들 수 없습니다.' }
    $tests = $artifacts | ConvertFrom-Json | Where-Object {
        $_.reason -eq 'compiler-artifact' -and $_.executable -and $_.profile.test
    }
    if ($tests.Count -lt 2) { throw '라이브러리와 앱 테스트를 찾을 수 없습니다.' }
    foreach ($test in $tests) {
        Invoke-MaruCheck $test.executable '--include-ignored --test-threads=1 --nocapture --quiet'
    }
}
finally {
    $env:MARU_ENGINE_DIR = $previousEngineDir
    Pop-Location
}
