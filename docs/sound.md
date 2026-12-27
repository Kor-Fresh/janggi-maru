# 장기마루 사운드

게임 화면 오른쪽 위 **스피커 → 사운드 설정**에서 바로 조절합니다. 음원과 출처 표시를 실행 파일에 포함하므로 별도 설치나 인터넷 연결이 필요 없습니다. 원 게시물 링크를 열 때만 인터넷을 사용합니다.

| 항목 | 처음 실행할 때 | 사용 방법 |
| --- | --- | --- |
| 전체 음소거 | 끔 | 두 채널의 설정을 유지한 채 모든 소리를 끕니다. |
| 장기알 효과음 | 켬 · 70% | 사람과 컴퓨터의 일반 착수 4종, 잡기 3종을 각각 직전과 다른 소리로 재생합니다. |
| 장군·멍군·외통 음성 | 켬 · 효과음 볼륨 공유 | 타격음과 별개로 켜고 끌 수 있습니다. |
| 배경음 | 끔 · 25% | 없음, 비, 바람, 숲, 시냇물, 장작, 백색소음, 가야금 산조 중에서 고릅니다. |

효과음과 배경음은 각각 0~100%로 조절할 수 있습니다. 잘못된 수, 한 수 쉼, 복기와 판 편집에서는 착수음이 나지 않습니다. 묘수 풀이에서는 정답을 놓을 때 소리가 납니다.

상대 궁을 공격하는 수에 “장군”, 장군을 풀어낸 수에 “멍군”을 알립니다. 장군을 풀면서 되받아 장군을 걸면 “장군”만, 외통으로 대국을 끝내거나 묘수 풀이에 성공하면 “외통”만 들립니다. 연속으로 응수할 때도 타격음은 즉시 나고 음성은 서로 겹치지 않도록 순서대로 나옵니다.

배경음을 고르면 바로 재생됩니다. **배경음** 스위치를 끄면 선택한 소리를 기억합니다. 같은 소리를 다시 누르거나 스위치를 켜면 재생이 시작됩니다. 선택한 소리가 없을 때 스위치를 켜면 빗소리가 납니다. **배경음 없음**을 고르면 배경음도 꺼집니다. 다른 배경음으로 바꾸면 1.5초에 걸쳐 전환됩니다. 새 대국을 시작해도 같은 배경음이 이어집니다.

Windows 설정 파일은 `%LOCALAPPDATA%\fresh-jangi\sound.json`입니다. 미리 듣기 상태는 저장하지 않습니다. 파일이 없거나 손상된 경우 기본값으로 시작합니다.

## 출처와 이용 조건

게임의 **사운드 설정 → 음원 출처**에서도 원본을 확인할 수 있습니다.

- 한국어 알림은 장기마루용으로 [OpenAI Sound](https://help.openai.com/en/articles/20001764-generating-sound-in-chatgpt-and-codex)에서 만든 합성 음성입니다. 세 알림마다 두 가지 발성을 번갈아 재생합니다. 각각의 음량을 조정해 44.1kHz 모노 PCM으로 저장했습니다. `check.wav`, `reply.wav`, `mate.wav`와 각 이름 뒤에 2가 붙는 파일의 이용에는 [OpenAI 이용약관](https://openai.com/policies/terms-of-use/)이 적용됩니다.
- [장기알 효과음](sound-effects.md)은 나무판 위의 체스 기물과 나무 블록 등 실제 타격 녹음을 조합했습니다. [자연 환경음](sound-nature.md)은 5종을 각각 65초로 편집했습니다. 원본은 모두 [CC0 1.0](https://creativecommons.org/publicdomain/zero/1.0/deed.ko)으로 공개됐습니다.
- 백색소음은 앱에서 무작위 표본을 연속으로 만들어 재생합니다. 외부 녹음을 사용하지 않습니다.
- 전통 국악은 국립국악원이 2022년에 녹음한 **최옥삼류 가야금 짧은 산조** 발췌본을 [공공누리 제1유형](https://www.kogl.or.kr/info/license.do)에 따라 사용했습니다. 이 유형은 출처를 표시하면 상업적 이용, 변경, 온·오프라인 공유를 허용합니다. 재배포 시 국립국악원의 출처 표시와 원본 링크를 유지하세요.

### 가야금 산조 원본

국립국악원의 아래 8개 악구를 순서대로 연결했습니다. 앞뒤 여백을 다듬고 음량과 잔향을 조절해 약 92초의 모노 Ogg Vorbis 파일 `gugak.ogg`로 편집했습니다.

| 국립국악원 저작물명 | 공공누리 원본 |
| --- | --- |
| `Gayageum_SJ_001_(3_4th_bpm65)` | [산조 001](https://www.kogl.or.kr/recommend/recommendDivView.do?division=audio&recommendIdx=51593) |
| `Gayageum_SJ_002_(3_4th_bpm65)` | [산조 002](https://www.kogl.or.kr/recommend/recommendDivView.do?division=audio&recommendIdx=51594) |
| `Gayageum_SJ_003_(3_4th_bpm65)` | [산조 003](https://www.kogl.or.kr/recommend/recommendDivView.do?division=audio&recommendIdx=51595) |
| `Gayageum_SJ_004_(3_4th_bpm70)` | [산조 004](https://www.kogl.or.kr/recommend/recommendDivView.do?division=audio&recommendIdx=51596) |
| `Gayageum_SJ_005_(3_4th_bpm70)` | [산조 005](https://www.kogl.or.kr/recommend/recommendDivView.do?division=audio&recommendIdx=51597) |
| `Gayageum_SJ_006_(3_4th_bpm70)` | [산조 006](https://www.kogl.or.kr/recommend/recommendDivView.do?division=audio&recommendIdx=51598) |
| `Gayageum_SJ_007_(3_4th_bpm70)` | [산조 007](https://www.kogl.or.kr/recommend/recommendDivView.do?division=audio&recommendIdx=51599) |
| `Gayageum_SJ_008_(3_4th_bpm70)` | [산조 008](https://www.kogl.or.kr/recommend/recommendDivView.do?division=audio&recommendIdx=51600) |
