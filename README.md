# statusline

Ligne de statut pour [Claude Code](https://claude.com/claude-code) sous
Windows : abonnement, modèle et effort, emplacement, contexte et
fenêtres de limitation — dans une capsule à compartiments colorés, rendue par
un binaire Rust en une quinzaine de millisecondes.

```
 ▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁
 Pro  Opus 5 xhigh  …\_plus-rust_ 
 ▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔
 ▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁
 ctx 34%  5h ▍  20% → 41% 15:00  7j ▉  45% 
 ▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔
```

Ici la forme dépliée, celle d'une console étroite ; sur une console large la
capsule tient sur un rang :

![La capsule sur un rang : abonnement, modèle, emplacement, contexte et fenêtres](guide/anatomie.svg)

Le **[guide utilisateur](guide.html)** montre chaque cas d'usage — abonnements,
marqueurs, emplacement, jauge, projections, paliers, repli en largeur — sur de
vraies sorties du binaire, et les explique. Sous `NO_COLOR`, tout ce qui n'est
que forme se retire — et la jauge garde ses sept crans de densité, faute de
rainure :

```
Pro Opus 5 xhigh …\_plus-rust_ ctx 34% · 5h ▒░ 20% → 41% 15:00 · 7j █░ 45%
```

## Ce qu'elle affiche

| Segment | Source |
|---|---|
| Abonnement (Pro, Max 5x/20x, Team, Enterprise) | `oauthAccount` de `~/.claude.json` — le payload n'en dit rien |
| Modèle, fenêtre au-delà de 200 k, effort, marqueurs `fast` / `sans réflexion` | payload |
| Emplacement relatif au projet (`…\feuille` au-delà d'un sous-dossier), branche Git | payload, `.git/HEAD` |
| Contexte occupé, en part du plafond du modèle | payload : jetons d'entrée de `current_usage` sur `context_window_size`, `used_percentage` en repli ; paliers 40 / 50 % |
| Fenêtre 5 h : jauge fine, valeur, projection à la remise à zéro ou `épuisé`, heure | payload + rythme mesuré, mémorisé dans un cache |
| Fenêtre 7 j : jauge fine, valeur, marqueurs `~` (mémorisée) et `≈` (estimée) | la plus remplie de la fenêtre globale et de la fenêtre propre au modèle relevée par `/usage` ; seuils selon la famille du modèle |
| Filet, facultatif : `🛟 3`, fichiers copiés avant modification dans la séance ; à l'alerte, `· 1 sans copie` ou `· muet depuis 4 min` | fichier d'état de la séance, s'il existe — voir [Intégration : le segment filet](#intégration--le-segment-filet) |

Chaque mesure prend le fond de son propre palier — ardoise, ambre sombre à
l'alerte, rouge sombre au critique — et son cadre l'encre de ses valeurs ;
l'arc entre deux mesures prend celle de la plus grave. La jauge des fenêtres
compte seize crans sur deux cellules, en huitièmes de bloc sur une rainure.
Chaque segment absent se retire
de lui-même ; la ligne n'est jamais vide et le programme rend toujours 0 : une
sortie vide effacerait la ligne dans l'interface, ce qui est pire qu'une
information partielle.

## Installation

Prérequis : Windows 10 ou 11. Windows Terminal est conseillé : il trace
lui-même les arcs Powerline (`U+E0B5`, `U+E0B7`), les blocs du cadre et les
huitièmes de la jauge (`▏` à `▉`, absents de Consolas), sans police
particulière.

Sans compiler : la dernière Release porte le binaire x64,
[`statusline.exe`](https://github.com/gnash1971/statusline/releases/latest/download/statusline.exe),
avec son empreinte `statusline.exe.sha256` — `(Get-FileHash statusline.exe).Hash`
doit la retrouver. Les Releases sont immuables et leur tag est signé
(`git verify-tag vX.Y.Z` après clonage). Avec Rust stable :

```bat
cd statusline-rs
cargo build --release
rem -> target\release\statusline.exe, à copier où l'on veut,
rem    par exemple %USERPROFILE%\.claude\statusline.exe
```

Puis, dans `%USERPROFILE%\.claude\settings.json` :

```json
"statusLine": {
  "type": "command",
  "command": "\"C:/chemin/vers/statusline.exe\"",
  "padding": 0,
  "refreshInterval": 1
}
```

`compiler-statusline.bat` enchaîne les deux — compilation, puis dépôt dans
`%USERPROFILE%\.claude` par `.new` / `.old`, un exécutable en cours d'usage ne
pouvant être écrasé mais bien renommé.

## Intégration : le segment filet

Le dernier compartiment de la capsule rend compte d'un programme tiers : un
mod de Claude Code, ou un hook, qui copie chaque fichier avant qu'un outil
d'écriture ne le modifie. Ce programme n'est pas dans ce dépôt. La ligne de
statut lit seulement le fichier d'état qu'il publie pour chaque séance :

```
%USERPROFILE%\.claude\filet\statut\<session_id>.json
```

```json
{ "version": 1, "session_id": "…", "copies": 3, "octets": 31744,
  "crees": 1, "sans_copie": 0, "maj_ms": 1791140941435, "battement_s": 30 }
```

- `copies` est le nombre affiché, `🛟 3`, sur l'ardoise ; `🛟 0` dit que le
  filet veille sans avoir encore rien copié.
- `sans_copie` > 0 fait passer le segment à l'alerte : fond ambre,
  `🛟 3 · 1 sans copie`.
- `battement_s` est facultatif. Le programme y promet de republier son état à
  ce rythme, même sans écriture. Si `maj_ms` (millisecondes Unix) n'a pas
  bougé depuis trois périodes, le segment passe à l'alerte,
  `🛟 3 · muet depuis 4 min`. Sans ce champ, rien n'est surveillé.
- `octets` et `crees` font partie du contrat mais ne sont pas affichés.

Le segment se retire, sans message, quand le fichier manque, dépasse 64 Kio,
ne se lit pas, porte une autre version ou une autre séance que celle du
payload. Sans programme qui l'écrive, la ligne est donc celle d'avant la
2.5.0. L'identifiant de séance n'entre dans le chemin que fait de chiffres
hexadécimaux et de tirets, 64 caractères au plus. La bouée occupe deux
cellules, que le calcul des bords et du repli compte comme telles.

## Contenu du dépôt

| Chemin | Rôle |
|---|---|
| `statusline-rs/` | Le crate : `serde_json` et `windows-sys`, rien d'autre ; seize modules, tests unitaires à attendus figés |
| `statusline.ps1` | Le script PowerShell d'origine : **oracle** du harnais, et repli sans compilation |
| `test-statusline.ps1` | Harnais de non-régression : les cas sont rejoués dans un `%LOCALAPPDATA%` isolé, sortie 1 à la première divergence |
| `compiler-statusline.bat` | Compile et déploie ; `/test` fait précéder le dépôt des tests du crate et du harnais, `/check` compile et compare sans rien écrire |
| `analyser-journal.ps1` | Active, arrête et dépouille le journal de diagnostic du binaire |
| `docs/statusline-rust.md` | Le dossier du portage et de chacune de ses évolutions, daté |
| `guide.html`, `guide/` | Le guide utilisateur illustré ; `guide/generer-guide.ps1` régénère ses figures à partir du binaire, dans un bac isolé |
| `SECURITY.md` | Comment signaler une vulnérabilité, ce que le binaire lit et n'envoie pas |
| `LICENSE-MIT`, `LICENSE-APACHE` | Double licence, au choix du destinataire |

## Tests

```bat
cd statusline-rs
cargo test
cd ..
pwsh -File test-statusline.ps1
compiler-statusline.bat /check
```

Depuis la capsule (2.0.0), l'oracle est gelé : sous couleur, la sortie du
binaire a une autre forme — fonds, caps, cadre — et le harnais compare les deux
sous `NO_COLOR`, où elle est, octet pour octet, celle du script. Les cas
colorés sont couverts par les tests du crate. Seule exception : les deux
retouches de la 2.3.0 changent la sortie sous `NO_COLOR`, et ont donc été
portées dans l'oracle à l'identique. La 2.4.0, elle, ne change rien sous
`NO_COLOR` : l'oracle n'a pas bougé. La 2.5.0 non plus : les payloads du
harnais n'ont pas de `session_id`, le segment filet en est donc toujours
absent, et les cas qui le portent sont couverts par les tests du crate.

La CI (`.github/workflows/ci.yml`) rejoue `cargo test`, `cargo build
--release`, `cargo fmt --check` et `cargo clippy --all-targets -- -D warnings`
sur Windows à chaque push sur `main` et sur chaque pull request ; les quatre
sont bloquants. Le jeton du workflow est en lecture seule, chaque action est
épinglée par le SHA de son commit — le dépôt l'exige — et Dependabot
(`.github/dependabot.yml`) signale par une pull request hebdomadaire les
nouvelles versions des actions et des dépendances Cargo ; la mise à jour est
appliquée à la source du dépôt puis déployée, et la PR se ferme d'elle-même.
CodeQL analyse les workflows et le crate à chaque push.

## Sécurité

Le binaire lit le payload que Claude Code lui passe, `~/.claude.json` (type
d'abonnement, dernier relevé `/usage`) et son propre cache sous
`%LOCALAPPDATA%\claude-code\`, et, s'il existe, le fichier d'état du filet de
la séance (64 Kio au plus) ; il n'ouvre aucune connexion et n'écrit que ce
cache. Une vulnérabilité se signale par le formulaire privé du dépôt, pas par
une issue : voir [`SECURITY.md`](SECURITY.md). La branche `main` et les
tags `v*` sont protégés par des rulesets (ni force-push, ni suppression,
signature exigée) ; les commits et les tags sont signés.

## État

Version 2.5.0 — un compartiment facultatif en bout de capsule, le segment
filet : `🛟 3` au calme, et l'alerte quand une écriture est restée sans copie
ou que le programme qui publie l'état s'est tu (voir [Intégration : le
segment filet](#intégration--le-segment-filet)). Sans fichier d'état, la
sortie est celle de la 2.4.0 à l'octet. 2.4.0 avait fait lire les mesures une
à une, chacune au fond et au cadre de son propre palier, et porté la jauge des
fenêtres de sept à seize crans, en huitièmes de bloc sur une rainure. 2.3.0
avait retiré le segment de version et replié l'emplacement en `…\feuille`,
2.2.1 borné la lecture du bloc de version (une alerte CodeQL fermée par le code
plutôt qu'écartée), 2.2.0 apporté la capsule cadrée sur trois rangs.
L'histoire, les mesures et les décisions sont dans `docs/statusline-rust.md`.

## Licence

Double licence, au choix du destinataire : [MIT](LICENSE-MIT) ou
[Apache 2.0](LICENSE-APACHE), la convention de l'écosystème Rust
(`license = "MIT OR Apache-2.0"` dans `Cargo.toml`). Toute contribution
soumise au dépôt est réputée offerte sous les deux.
