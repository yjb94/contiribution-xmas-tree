# Fixtures

앱이 읽는 데이터는 GitHub GraphQL API뿐이다. 이 스킬은 데이터를 만들거나 바꾸지 않으므로 되돌릴 원래 내용이 없다.

| ID | 값 | 용도 |
| --- | --- | --- |
| `fake-week` | `app.test.contract` 첫 줄의 `answer fetch` | 7일짜리 가짜 응답. 합계 11, green 4, snowy 361 |
| `fake-year` | `a full year draws a tree and one snowflake per day without a contribution` 테스트 안의 `answer fetch` | 365일짜리 가짜 응답. 합계 1573, green 257, snowy 108. 빈 날 108개가 모두 눈이 된다 |
| `active-user` | `torvalds` | live 구동용 공개 계정. 숫자는 매일 바뀐다(2026-12-08 green 357, snowy 8) |
| `moderate-user` | `gvanrossum` | 잎과 눈이 둘 다 많은 live 계정. 연출과 눈을 눈으로 볼 때 쓴다(2026-12-08 green 139, snowy 226) |
| `empty-user` | `defunkt` | 2026-12-08 기준 contribution이 0인 live 계정. 잎 없이 줄기와 별만 서고(칸 10개) 눈 365개가 내린다. `scene-live.sh`는 모두 PASS다 |
| `unknown-user` | `no--such--user` | 연속 하이픈은 GitHub 로그인에 쓸 수 없어 영원히 존재하지 않는 이름 |

가짜 응답은 어떤 사용자명에도 같은 답을 준다. 테스트의 `octo`, `busy`는 URL에 실리는 이름일 뿐이다.

contribution이 0인 가짜 응답 fixture는 아직 없다. 빈 트리 경로를 테스트로 검증하려면 추가한다.
