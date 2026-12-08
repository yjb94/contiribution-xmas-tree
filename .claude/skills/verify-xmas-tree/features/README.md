# ContributionXmasTree verification map

이 디렉터리는 ContributionXmasTree의 사용자 대면 동작을 검증하는 데 쓰는, 유지되는 원천이다. 앱을 구동하기 전에 이 색인을 읽고, 해당하는 기능 파일을 레시피로 쓴다.

## Baseline preconditions

- `export PATH="$HOME/.bun-1.4.2/bin:$HOME/.cargo/bin:$PATH"`를 실행했다.
- `.claude/skills/verify-xmas-tree/scripts/doctor.sh`에서 토큰 줄을 뺀 나머지가 `ok`다.
- live 구동을 하려면 토큰 줄도 `ok`여야 한다.

## Driving conventions

- 테스트는 `bun exact.mjs test web`, 전체 검사는 `bun exact.mjs verify web --shots <dir>`, 손으로 하는 구동은 `bun exact.mjs agent web "<op>" ...`다.
- 핸들은 `testId`다. 좌표를 쓰지 않는다.
- 시간은 `clock data`, `clock settle`, `clock +<ms>`로만 진행시킨다.
- 테스트는 파일 첫 줄의 `answer fetch`로 GitHub 응답을 가짜로 넣는다. 실제 GitHub는 agent의 live 구동과 `scripts/share-live.sh`, `scripts/scene-live.sh`만 부른다.
- 캔버스의 픽셀은 테스트와 agent로 판정하지 않는다. `scripts/scene-live.sh`가 진짜 Chrome의 스크린샷으로 판정한다.

## Proof and skip reporting

- 증거는 `.exact/evidence/<UTC 시각>/`에 둔다. 보고에 그 경로와 `verify`의 마지막 줄을 그대로 옮긴다.
- 테스트 통과와 live 통과를 구분해서 보고한다. 토큰이 없어 live 구동을 못 했으면 미검증으로 적는다.
- 한 진입점으로 검증한 것을 다른 진입점까지 검증했다고 보고하지 않는다.

## Feature entry contract

각 기능 파일은 H1 제목과 문단 하나로 시작하고, `Sub-features`, `How to get to it (user POV)`, `Driving it with exact.mjs`, `Gotchas` 네 절을 이 순서로 쓴다.

## Features

- [Home page](./home-page.md)는 홈 렌더링, 사용자명 입력, 없는 사용자 제출을 다룬다.
- [Contribution tree](./contribution-tree.md)는 버튼 제출, Enter 제출, 딥링크로 트리와 통계에 도달하는 경로, 등장 연출, 3D 장면과 평면 전환, 오너먼트와 별, 3D 눈을 다룬다.
- [Share and back](./share-and-back.md)는 공유 링크 복사와 홈으로 돌아가기를 다룬다.

## Not covered

- iOS, Android, macOS 호스트. 아직 빌드한 적이 없다.
- 배포된 사이트. `bun exact.mjs web-build --out dist`가 정적 산출물을 내는 것까지만 확인했다.
- WebGPU가 없는 실제 브라우저. `scene-live.sh`는 Chrome의 `--disable-features=WebGPUService`로 어댑터가 없는 상태를 흉내 낸다.
- 1x가 아닌 화면 배율에서의 3D 장면. `scene-live.sh`는 `--force-device-scale-factor=1`로 돈다.
