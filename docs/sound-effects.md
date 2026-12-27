# 장기알 효과음 출처

실제 기물을 나무판에 놓는 소리와 나무끼리 부딪히는 소리를 조합해 장기알의 타격감을 표현했다. 모든 원본은 Freesound에서 [CC0 1.0](https://creativecommons.org/publicdomain/zero/1.0/deed.ko)으로 공개한 녹음이다. 상업적 이용, 편집 및 재배포가 허용된다.

| 녹음자 | 원본 | 사용 구간과 용도 |
| --- | --- | --- |
| el_boss | [Piece Placement.mp3](https://freesound.org/people/el_boss/sounds/546119/) | 일반 착수 시 나무판에 기물을 놓는 소리 |
| el_boss | [Piece Capture.mp3](https://freesound.org/people/el_boss/sounds/546120/) | 잡기 시 나무판에서 나는 기물 충격음 |
| MattyCauldron | [Chess Pieces](https://freesound.org/people/MattyCauldron/sounds/765866/) | 서로 다른 기물을 놓을 때의 울림 7개 |
| xowbrknw | [wood blocks](https://freesound.org/people/xowbrknw/sounds/791852/) | 작은 나무 블록이 맞닿는 순간의 짧은 타격음 |
| vibe_crc | [piece_of_wood_thrown_or_dropped.wav](https://freesound.org/people/vibe_crc/sounds/59319/) | 나무 바닥에 나무 조각을 놓을 때 나는 낮은 울림 |

## 편집과 파일 구성

원본의 고음질 미리 듣기 파일에서 타격 구간을 잘라 앞쪽 무음을 제거하고, 재생 속도와 주파수 대역을 조절해 섞었다. 잡기에서는 첫 충격 직후에 낮은 울림을 더 크게 섞어 착수와 구분했다. 끝부분은 잔향을 서서히 줄였다.

`src/assets/audio/`에 일반 착수용 `move1.wav`부터 `move4.wav`까지, 잡기용 `capture1.wav`부터 `capture3.wav`까지 저장했다. 각 파일은 길이 0.25초의 모노 44.1kHz 16비트 PCM WAV다.
