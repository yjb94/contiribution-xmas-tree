# Home page

홈 화면은 트리 화면과 같은 밤하늘(위 `#1b2036`에서 아래 `#2a3256`으로 가는 세로 그라데이션)이다. 제목 `Github Christmas Tree`는 밤하늘 위에 초록 칸으로만 쓰여 있고, 눈은 제목과 폼 뒤로 칸 단위로 내린다. 그 아래에 라벨 없는 유리 입력창(placeholder `GitHub username`)과 green-2로 물든 유리 버튼 `Let it snow`가 있다. 제출하면 이름이 트리의 제목으로 날아가는 동안 홈의 글자 나무와 눈이 0.3초 동안 사라지고 폼이 한 `pitch` 가라앉는다. 트리의 밤하늘은 같은 색이라 화면이 한 번에 바뀌지 않는다. 존재하지 않는 사용자명이면 이름이 입력창으로 날아 돌아오고, 문장 없이 폼이 작게 잦아들며 흔들리고(왼쪽 6px, 오른쪽 4px, 왼쪽 2px), 입력값은 그대로 남는다. Back으로 돌아올 때도 이름은 입력창으로 날아와 남지만 흔들리지 않는다.

## Sub-features

- `home-render`는 제목, 유리 입력창, 유리 버튼을 그린다. 화면은 라이트와 다크에서 같다(`color-scheme="dark"`).
- `home-2d`는 WebGPU가 없을 때의 홈이다. 2D 제목 아래 폼이 가운데에 모이고 DOM 눈이 내린다. 로더와 3D 장면은 없고, 끌어도 바뀌는 것이 없다.
- `home-3d`는 WebGPU가 있을 때 제목의 글자마다 나무 하나를 세 줄 세 깊이에 세운 3D 장면(`home-scene`)이다. 눈이 끝없이 내려 글자 나무와 들판에 쌓인다. 장면은 탭을 받지 않는다. DOM 제목은 투명하고(접근성 이름은 남는다) DOM 눈은 없다. 홈(`home`)을 아래로 끌면 글자가 손가락만큼 뒤로 눕고, 반을 넘겨 떼거나 아래로 튕기면 평평한 제목이 되며 그 위의 눈은 떨어진다. 위로 끌면 다시 선다. 입력창에서 시작한 끌기는 시점을 바꾸지 않는다. 2D/3D 버튼은 없다.
- `home-sequence`는 WebGPU가 있을 때 여는 순서다. 장면이 0.3초 안에 그려지지 않으면 로더(`loader`), 그려지면 평평한 제목이 곧바로 글자 나무로 일어난다. 5초 안에 그려지지 않으면 2D 홈이 대신 선다.
- `home-empty-submit`은 이름 없이(공백만) 제출하면 홈에 머문 채 폼을 흔들고 `haptic("error")`를 울린다. `sending the form without a name shakes it where it is` 테스트가 `refused`가 켜졌다 0.4초 뒤 꺼지는 것과 화면이 홈에 남는 것을 본다.
- `home-unknown-user`는 없는 사용자명 제출 뒤 트리에서 홈으로 돌아와 폼을 흔든다. 이름은 입력창에 남고 버튼은 다시 눌린다.

## How to get to it (user POV)

- 앱을 `/`로 연다.
- 트리 화면에서 바의 Back을 누른다([Share and back](./share-and-back.md)에서 다룬다).

## Driving it with exact.mjs

Preconditions:

- Baseline preconditions를 충족했다.

- **홈 렌더링.** `home writes the title in green days on the night sky, above the form` 테스트가 확인한다. `username`의 접근성 이름이 `GitHub username`이고 `submit`이 있고 `tree`가 없다. `lettering`의 접근성 이름이 `Github Christmas Tree`다. 글자의 첫 칸(`home.rows.0.cells.0`)이 초록 세 단계 중 하나이고, 글자 사이 칸(`home.rows.1.cells.1`)과 마지막 칸(`home.rows.17.cells.31`)이 `transparent`이고, 눈송이가 365개(`home.flakes.364.id`)다.
- **WebGPU 없는 홈.** `without WebGPU the home is the 2D title under DOM snow, with no 3D scene or loader, and a drag on it changes nothing` 테스트가 `answer source loadHome`으로 `gpu: false`인 홈을 넣고, `home-flake-f0`이 있고 6초 뒤에도 `home-scene`, `loader`가 없으며, 홈을 끌어도 2D 제목과 입력창이 그대로인지 확인한다. 브라우저의 WebGPU를 끄는 테스트 스위치는 Exact에 없어서 이 경로의 그림은 WebGPU 없는 브라우저로만 본다. 그림은 `verify web --shots <dir>`의 `web-390x844-light.png`와 `web-1280x900-dark.png`를 열어 본다. 첫 화면은 시계 0이라 눈송이가 아직 화면 위에 있다. 내리는 눈은 `bun exact.mjs agent web "clock data" "clock +6000" "screenshot .exact/evidence/home.png"`로 본다.
- **홈 3D와 여는 순서.** `with WebGPU the home's flat title rises into a tree for each letter as soon as it draws, and a drag lays it flat and stands it up` 테스트가 `homeDrawn`의 `presented`, `letters == 19`, `snow == "falling"`, 로더가 없음을 보고, 0.3초 뒤 `view == "turning"`, 1초 더 지나 `view == "3d"`를 확인한다. 그다음 250포인트 아래로 끌어 잡고 있는 동안 `turning`, 뗀 뒤 `flat`, 짧게 위로 튕긴 뒤 `3d`이고 `draft`가 비어 있는지 본다. 여는 프레임은 `bun exact.mjs agent web --size 390x844 "clock data" "screenshot .exact/evidence/rise.png over 1600 every 200"`으로 본다. 에이전트에서는 장면이 시계 0에 그려지므로 로더는 나오지 않는다. 로더는 느린 기기에서 사람이 본다. 그림은 `bun exact.mjs agent web --size 390x844 "clock data" "clock +3000" "screenshot .exact/evidence/home3d.png" "tap home drag 0 250 from 195 200 press 20 over 200 hold 100" "screenshot .exact/evidence/home-flat.png over 1400 every 200"`로 본다.
- **없는 사용자 제출.** `an unknown name goes to the tree, then back into the home's input, which shakes` 테스트가 GitHub 응답을 `{"data":{"user":null}}`로 바꾸고, `username`에 `no--such--user`를 입력해 `submit`을 누른 뒤 트리에 공유가 들어오지 않고, 트리가 0.3초 동안 이름 둘레에서 사라진 뒤(`leaving`) `tree`가 없고, 이름이 날아 돌아오는 동안 `draft`가 비었다가 그 뒤 그대로이고, `refused`가 켜졌다가 꺼지고, `submit`이 켜져 있는지 확인한다.
- **흔들림.** `bun exact.mjs agent web "clock data" "type username no--such--user" "tap submit" "clock data" "screenshot .exact/evidence/shake.png over 1700 every 65"`로 프레임을 본다. 이름이 제목으로 날아갔다가 입력창으로 돌아오고(약 1.2초), 그 뒤 폼이 0.3초 동안 왼쪽 6px, 오른쪽 4px, 왼쪽 2px로 잦아들며 흔들린 뒤 제자리로 와야 한다(2026-12-09 확인).
- **live.** `bun exact.mjs agent web "type username no--such--user" "tap submit" "clock data" "clock settle" tree "state draft"`를 실행한다. 트리에 `tree`가 없고 `draft`가 `no--such--user`여야 한다.

## Gotchas

- 없는 사용자에 대해 앱은 화면에 아무 문장도 보여 주지 않는다. 답은 0.3초 흔들림과 `haptic("error")`다. 테스트의 증명은 화면이 홈에 남는 것, `draft`, 켜진 `submit`이다. 흔들림은 테스트가 단언하지 않으므로 프레임으로 본다. Reduce Motion이면 흔들리지 않는다.
- Reduce Motion이면 홈의 눈은 떨어지던 자리에 멈춰 있다. agent의 정지 스크린샷은 유한한 애니메이션을 끝 상태로 잡는다고 알리지만, 2026-12-08 확인에서는 멈춘 눈송이가 흩어져 찍혔다.
- 토큰이 거부돼도 live 구동의 결과는 같다. 이 경우 없는 사용자 경로를 증명한 것이 아니다. `doctor.sh`의 토큰 줄을 먼저 본다.
- 눈송이 위치와 속도는 실행마다 다른 seed에서 나온다. 테스트에서 고정하려면 파일 맨 위에 `seed 2`를 둔다. 스크린샷 diff로 회귀를 판정하지 않는다.
- fixture는 `unknown-user`다. 되돌릴 것은 없다.
