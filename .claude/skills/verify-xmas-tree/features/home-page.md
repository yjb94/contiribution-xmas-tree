# Home page

홈 화면은 트리 화면과 같은 밤하늘(`#25305d`)이다. 제목 `Github Christmas Tree`는 밤하늘 위에 초록 칸으로만 쓰여 있고, 눈은 제목과 폼 뒤로 칸 단위로 내린다. 그 아래에 라벨 없는 유리 입력창(placeholder `GitHub username`)과 green-2로 물든 유리 버튼 `Let it snow`가 있다. 존재하지 않는 사용자명을 제출하면 문장 없이 폼이 한 칸씩 좌우로 흔들리고, 화면과 입력값은 그대로 남는다.

## Sub-features

- `home-render`는 제목, 눈, 유리 입력창, 유리 버튼을 그린다. 화면은 라이트와 다크에서 같다(`color-scheme="dark"`).
- `home-3d`는 WebGPU가 있을 때 제목의 글자마다 나무 하나를 세 줄 세 깊이에 세운 3D 장면(`home-scene`)이다. 눈이 끝없이 내려 글자 나무와 들판에 쌓이고, 탭하면 그 자리에 눈송이 6개가 내린다. 장면이 그려지면 DOM 제목과 DOM 눈은 투명해진다. 2D/3D 전환을 누르면 글자가 뒤로 누워 평평한 제목이 되고 그 위의 눈은 떨어진다.
- `home-unknown-user`는 없는 사용자명 제출 뒤 폼을 흔들고 홈에 머문다. 버튼은 다시 눌린다.

## How to get to it (user POV)

- 앱을 `/`로 연다.
- 트리 화면에서 바의 Back을 누른다([Share and back](./share-and-back.md)에서 다룬다).

## Driving it with exact.mjs

Preconditions:

- Baseline preconditions를 충족했다.

- **홈 렌더링.** `home writes the title in green days on the night sky, under snow, above the form` 테스트가 확인한다. `username`의 접근성 이름이 `GitHub username`이고 `submit`이 있고 `tree`가 없다. `lettering`의 접근성 이름이 `Github Christmas Tree`다. 글자의 첫 칸(`home.rows.0.cells.0`)이 초록 세 단계 중 하나이고, 글자 사이 칸(`home.rows.1.cells.1`)과 마지막 칸(`home.rows.17.cells.31`)이 `transparent`다. 눈송이 `home-flake-f0`부터 `home-flake-f364`까지 있다. 그림은 `verify web --shots <dir>`의 `web-390x844-light.png`와 `web-1280x900-dark.png`를 열어 본다. 첫 화면은 시계 0이라 눈송이가 아직 화면 위에 있다. 내리는 눈은 `bun exact.mjs agent web "clock data" "clock +6000" "screenshot .exact/evidence/home.png"`로 본다.
- **홈 3D.** `with WebGPU the home's title stands as a tree for each letter, under snow that a tap adds to` 테스트가 `homeDrawn`의 `presented`, `letters == 19`, `view == "3d"`, `snow == "falling"`과 `home-scene` 탭 뒤 `dropped == 6`을 확인한다. 그림은 `bun exact.mjs agent web --size 390x844 "clock data" "clock +3000" "screenshot .exact/evidence/home3d.png" "tap mode-toggle" "screenshot .exact/evidence/home-flat.png over 1400 every 200"`로 본다.
- **없는 사용자 제출.** `an unknown name stays on the home screen` 테스트가 GitHub 응답을 `{"data":{"user":null}}`로 바꾸고, `username`에 `no--such--user`를 입력해 `submit`을 누른 뒤 `tree`가 없고, `draft`가 그대로이고, `submit`이 켜져 있는지 확인한다.
- **흔들림.** `bun exact.mjs agent web "clock data" "type username no--such--user" "tap submit" "clock data" "screenshot .exact/evidence/shake.png over 455 every 65"`로 프레임을 본다. 폼이 한 칸씩 왼쪽, 오른쪽, 왼쪽으로 튄 뒤 제자리로 와야 한다(2026-12-08 확인).
- **live.** `bun exact.mjs agent web "type username no--such--user" "tap submit" "clock data" "clock settle" tree "state draft"`를 실행한다. 트리에 `tree`가 없고 `draft`가 `no--such--user`여야 한다.

## Gotchas

- 없는 사용자에 대해 앱은 화면에 아무 문장도 보여 주지 않는다. 답은 0.39초 흔들림과 `haptic("error")`다. 테스트의 증명은 화면이 홈에 남는 것, `draft`, 켜진 `submit`이다. 흔들림은 테스트가 단언하지 않으므로 프레임으로 본다. Reduce Motion이면 흔들리지 않는다.
- Reduce Motion이면 홈의 눈은 떨어지던 자리에 멈춰 있다. agent의 정지 스크린샷은 유한한 애니메이션을 끝 상태로 잡는다고 알리지만, 2026-12-08 확인에서는 멈춘 눈송이가 흩어져 찍혔다.
- 토큰이 거부돼도 live 구동의 결과는 같다. 이 경우 없는 사용자 경로를 증명한 것이 아니다. `doctor.sh`의 토큰 줄을 먼저 본다.
- 눈송이 위치와 속도는 실행마다 다른 seed에서 나온다. 테스트에서 고정하려면 파일 맨 위에 `seed 2`를 둔다. 스크린샷 diff로 회귀를 판정하지 않는다.
- fixture는 `unknown-user`다. 되돌릴 것은 없다.
