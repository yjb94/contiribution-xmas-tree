# ContributionXmasTree verification map

이 디렉터리는 ContributionXmasTree의 사용자 대면 동작을 검증하는 데 쓰는, 유지되는 원천이다. 앱을 구동하기 전에 이 색인을 읽고, 해당하는 기능 파일을 레시피로 쓴다.

## Baseline preconditions

- `export PATH="$HOME/.bun-1.4.2/bin:$HOME/.cargo/bin:$PATH"`를 실행했다.
- `.claude/skills/verify-xmas-tree/scripts/doctor.sh`에서 토큰 줄을 뺀 나머지가 `ok`다.
- live 구동을 하려면 토큰 줄도 `ok`여야 한다.

## Driving conventions

- 증명은 `bun exact.mjs verify web --shots <dir>`(테스트 전체와 끝 화면)와 `bun test`(트리 알고리즘)다. 손으로 하는 구동은 `bun exact.mjs agent web "<op>" ...`다.
- 핸들은 `testId`다. 캔버스의 한 점을 누르거나 누른 채 끌 때만 `tap scene down at <x> <y>`로 좌표를 쓴다.
- 시간은 `clock data`, `clock settle`, `clock +<ms>`로만 진행시킨다. `clock until state`는 시계를 멈춘 채 기다리므로 장면을 기다리는 데 쓰지 않는다.
- 테스트는 파일 첫 줄의 `answer fetch`로 GitHub 응답을 가짜로 넣는다. 실제 GitHub는 agent의 live 구동만 부른다.
- 3D 캔버스의 그림은 `verify --shots`의 끝 화면과 agent의 `screenshot … over … every …` 프레임을 직접 읽어 확인한다.

## Proof and skip reporting

- 증거는 `.exact/evidence/<UTC 시각>/`에 둔다. 보고에 그 경로와 `verify`의 마지막 줄을 그대로 옮긴다.
- 테스트 통과와 live 통과를 구분해서 보고한다. 토큰이 없어 live 구동을 못 했으면 미검증으로 적는다.
- 한 진입점으로 검증한 것을 다른 진입점까지 검증했다고 보고하지 않는다.

## Feature entry contract

각 기능 파일은 H1 제목과 문단 하나로 시작하고, `Sub-features`, `How to get to it (user POV)`, `Driving it with exact.mjs`, `Gotchas` 네 절을 이 순서로 쓴다.

## Features

- [Home page](./home-page.md)는 홈 렌더링, 사용자명 입력, 없는 사용자 제출을 다룬다.
- [Contribution tree](./contribution-tree.md)는 버튼 제출, Enter 제출, 딥링크, 바의 제목과 총합, 트리 모양과 명암, 등장 연출, 3D 장면, 오너먼트와 별, 땅의 블록 지형, 3D 눈, 누르거나 누른 채 끈 자리의 눈, 구석의 2D/3D 토글, 로드 실패를 다룬다.
- [Share and back](./share-and-back.md)는 공유 시트, 공유 시트가 없을 때의 복사, 바의 유리 Back으로 홈에 돌아가기를 다룬다.

## Not covered

- iOS, Android, macOS 호스트. 아직 빌드한 적이 없다.
- 배포된 사이트. `bun exact.mjs web-build --out dist`가 정적 산출물을 내는 것까지만 확인했다.
- WebGPU가 없는 실제 브라우저. Exact의 웹 구동은 GPU 앱에 늘 WebGPU가 되는 Chrome을 쓰고, 그것을 끄는 옵션이 없다. 테스트는 `answer source loadHome`으로 `gpu`를 거짓으로 둔다. 화면을 보려면 `modules/web/index.js`의 `gpu`를 잠시 `false`로 바꿔 구동하고 되돌린다(2026-12-09에 그렇게 상자의 깔림, 튀기, 모이기, 눈을 봤다). 이때 agent의 `prefer prefers-reduced-motion reduce`는 이동 뒤에 `still`로 이어지지 않아 Reduce Motion의 상자는 보지 못했다.
- 공유 시트가 받은 주소와 실제 클립보드에 쓴 내용. 테스트와 agent는 공유 시트를 응답을 기다리는 요청으로, 클립보드를 세션의 메모리로 대신하므로, 테스트는 넘기는 값과 버튼 상태만 확인한다.
- Safari, Firefox, 실제 기기.
