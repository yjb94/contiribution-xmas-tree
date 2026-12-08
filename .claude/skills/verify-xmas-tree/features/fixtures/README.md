# Fixtures

앱이 읽는 데이터는 GitHub GraphQL API뿐이다. 이 스킬은 데이터를 만들거나 바꾸지 않으므로 되돌릴 원래 내용이 없다.

| ID | 값 | 용도 |
| --- | --- | --- |
| `fake-quiet-year` | `app.test.contract` 첫 줄의 `answer fetch` | 365일(53주)짜리 가짜 응답. 마지막 주에만 contribution이 있다. 합계 11, green 4, snowy 361 |
| `fake-year` | `a full year draws a tree and one snowflake per day without a contribution` 테스트 안의 `answer fetch` | 365일짜리 가짜 응답. 합계 1573, green 257, snowy 108 |
| `fake-empty-year` | `a year without a green day goes from its calendar straight to gathering` 테스트 안의 `answer fetch` | contribution이 없는 365일(53주)짜리 가짜 응답. 오너먼트 0, 줄기와 별만 선다 |
| `active-user` | `torvalds` | live 구동용 공개 계정. 빈 날이 적다(2026-12-08 green 357, snowy 8) |
| `moderate-user` | `gvanrossum` | 잎과 눈이 둘 다 많은 live 계정(2026-12-08 green 139, snowy 226) |
| `empty-user` | `defunkt` | 2026-12-08 기준 contribution이 0인 live 계정. 줄기와 별만 서고 눈 365개가 내린다 |
| `unknown-user` | `no--such--user` | 연속 하이픈은 GitHub 로그인에 쓸 수 없어 영원히 존재하지 않는 이름 |

가짜 GitHub 응답은 GitHub처럼 1년(53주)이어야 한다. 잔디 표의 칸 크기는 응답의 주 수로 정해져서, 한 주짜리 응답은 칸 하나를 화면보다 크게 그리고 `verify`의 끝 화면 검사가 그 칸을 넘침과 대비 문제로 잡는다.

가짜 응답은 어떤 사용자명에도 같은 답을 준다. 테스트의 `octo`, `busy`, `idle`, `cat`은 URL에 실리는 이름일 뿐이다. live 계정의 숫자는 매일 바뀐다.
