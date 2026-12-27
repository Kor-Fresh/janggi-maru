# 장기마루 · 오픈소스 한국 장기 게임

**[Windows x64 실행파일 바로 받기 ↓](https://github.com/Kor-Fresh/janggi-maru/releases/latest/download/JanggiMaru.exe)**　·　[릴리스 내역과 파일 검증값](https://github.com/Kor-Fresh/janggi-maru/releases/latest)　·　[사용 설명서](docs/guide.md)

장기마루는 **[GNU GPL v3](LICENSE)로 배포하는 오픈소스 장기 게임**입니다. **카카오장기 방식의 점수 규칙**을 기본으로 적용합니다. Windows에서 컴퓨터와 한 판 두고, 놓친 수를 복기하고, 묘수를 연습하는 장기도우미로 활용해 보세요. 한 PC에서 두 사람이 번갈아 두거나 서로 다른 기력의 AI끼리 대국하는 모습도 볼 수 있습니다.

스톡피시(Stockfish) 기반 장기 엔진 [Fairy-Stockfish](https://github.com/fairy-stockfish/Fairy-Stockfish)와 장기용 신경망을 실행파일에 담아 별도 설치 없이 오프라인에서 대국할 수 있습니다.

![장기마루에서 초가 중급 컴퓨터 한과 대국하는 화면](docs/janggi-maru.png)

## 첫 대국 시작하기

1. 위의 **실행파일 바로 받기**를 눌러 `JanggiMaru.exe`를 실행하세요. 다른 Windows x64 PC에도 이 파일 하나만 복사하면 됩니다.
2. 처음에는 아래쪽 파란 **초**가 내 기물입니다. 움직일 기물을 클릭한 뒤 도착할 점을 클릭하거나 기물을 끌어 놓으세요.
3. 컴퓨터 이름 아래 **중급 ▾**에서 난이도를, **자동 ▾**에서 기풍을 바꿉니다. 진영별 선택은 다음 실행에도 유지됩니다.
4. 차림이나 제한 시간을 정하려면 **새 대국**을 누르세요. 진행 중인 판을 유지하면서 대국자만 바꾸려면 초·한 옆의 사람 또는 모니터 아이콘을 누르세요.

## 주요 기능

| 하고 싶은 일 | 사용 방법 |
| --- | --- |
| AI 기력 조절 | 초급 · 중급 · 고수 · 초고수 · 신 중 하나를 선택합니다. 가장 강한 설정은 **신 · 자동**입니다. |
| 포진 연습 | **자동 · 면포 · 면상 · 변칙**을 선택합니다. 기풍은 양쪽 합계 첫 20수에 반영되며 판세에 따라 다른 수를 둘 수 있습니다. |
| AI끼리 대국 | 양쪽을 모니터로 바꿉니다. 예를 들어 초는 고수·면포, 한은 초고수·면상으로 설정하고 관전하다가 직접 이어 둘 수 있습니다. |
| 힌트와 수 분석 | **힌트** 또는 **수 분석**에서 추천 수를 선택하세요. 두 초록색 원과 화살표가 움직일 기물과 도착점을 알려 줍니다. |
| 기보 저장과 복기 | **Ctrl+S**로 저장하고 **Ctrl+O**로 엽니다. 기보에서 수를 누른 뒤 방향키로 앞뒤를 살피거나 자동 재생합니다. 단일 GIB 기보도 [지원 범위](docs/guide.md) 안에서 읽습니다. |
| 묘수 풀이와 판 편집 | **묘수 풀이**로 한 수 외통 문제에 도전하거나 **판 편집**에서 원하는 국면을 만들어 대국을 시작합니다. |
| 점수와 장기판 | 톱니바퀴의 **대국 설정**에서 기본 또는 카카오장기 방식(초기값)을 선택합니다. **장기판 설정**에서 한글·한자, 판 색과 좌표 표시를 바꿉니다. |
| 소리 | 스피커 버튼에서 장기알 소리, 장군·멍군·외통 음성, 자연음과 가야금 배경음을 조절합니다. |

## 카카오장기 점수 규칙

첫 실행 시 **카카오장기**가 선택됩니다. 양쪽 모두 72점으로 시작하며, 승패를 비교할 때 한에 덤 1.5점을 더합니다.

- 어느 한쪽의 남은 기물 점수가 덤을 제외하고 **10점 이하**가 되거나 양쪽 합계 **200수**에 도달하면 점수로 판정합니다. 기물을 잡거나 장군을 부른 수에서는 판정을 미룹니다.
- 양쪽이 연속으로 한 수씩 쉬어도 점수로 판정합니다. 외통이 발생하면 외통 판정이 우선합니다.
- 톱니바퀴의 **대국 설정 → 점수 모드**에서 일반 방식인 **기본**으로 바꿀 수 있습니다.

공개된 대국 사례를 참고해 구현했으며 세부 예외는 공식 규칙과 다를 수 있습니다. [판정 기준과 참고 자료](docs/guide.md) · [점수 계산 코드](src/domain/scoring.rs)

## AI 엔진 확인

**엔진이 실행됐는지 어떻게 확인하나요?**

컴퓨터가 수를 둔 직후 이름에 **Stockfish**가 표시됩니다. 첫 실행 때 사용자 폴더의 `%LOCALAPPDATA%\fresh-jangi\Engines`에 엔진을 자동으로 준비합니다. 실행이 제한되거나 응답이 늦으면 **자체 AI**가 대신 둡니다.

## 소스 코드와 빌드 방법

Windows x64에서 Rust MSVC, C++ 빌드 도구, Windows SDK를 준비한 뒤 프로젝트 폴더에서 PowerShell로 실행하세요.

```powershell
./scripts/package.ps1
./scripts/test-portable.ps1
```

첫 빌드에는 의존성과 공식 엔진을 받기 위한 네트워크가 필요합니다. 결과물은 `output/장기마루.exe`입니다. 배포용 파일명은 `JanggiMaru.exe`입니다.

- [장기마루 소스 코드](src) · [빌드와 단독 실행 검증](docs/development.md)

## 라이선스

장기마루 자체 소스 코드는 **GNU General Public License v3.0 only** (`GPL-3.0-only`)로 배포합니다. [라이선스 전문](LICENSE)의 조건에 따라 사용·수정·재배포할 수 있습니다. 외부 엔진과 음원 등에는 각각의 이용 조건이 적용됩니다.

- [음원 출처와 이용 조건](docs/sound.md)
- [Fairy-Stockfish 14.0.1 XQ](https://github.com/fairy-stockfish/Fairy-Stockfish/releases/tag/fairy_sf_14_0_1_xq) · Fabian Fichter 및 기여자 · GNU GPL v3. 앱의 **F1 → 엔진 소스·라이선스 저장**에서 엔진 원본 소스, 신경망, 저작자 목록과 라이선스를 저장할 수 있습니다.

**Janggi Maru** is an open-source Korean chess (Janggi) game for Windows x64, licensed under GPL-3.0-only. It supports offline play with Fairy-Stockfish AI, local two-player games, match replay, puzzles and a position editor. The interface is in Korean.
