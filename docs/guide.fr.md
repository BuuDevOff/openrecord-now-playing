# OR Now Playing : guide d'utilisation

[English](guide.md)

## Afficher la musique

1. Activez le plugin dans le Marketplace d'OpenRecord et acceptez ce qu'il
   demande.
2. Dans Production, choisissez **Ajouter une source > Plugin**, puis **OR Now
   Playing**.
3. Lancez de la musique. La source apparaît.

Tant que rien n'est joué, la source est vide : vous ne voyez que son cadre, et
pouvez la placer.

Vous pouvez ajouter la source plusieurs fois, chacune avec ses réglages.

## Réglages

| Réglage | Ce qu'il fait |
|---|---|
| Modèle | Carte compacte, bandeau large, grande pochette, texte seul, vinyle, vinyle qui tourne |
| Couleurs | De la pochette, sombres, claires, ou vos couleurs de fond, de texte et de barre |
| Opacité du fond | De 0 (aucun fond) à 100 |
| Taille du texte | Le texte et ce qui l'accompagne. Préférez-la à l'étirement de la source : le texte reste net |
| Largeur | De la source. Pour la grande pochette, la taille de la pochette |
| Coins arrondis | 0 pour des coins droits |
| Titres longs | Défilent, ou sont coupés par des points de suspension |
| Afficher l'album | Après l'artiste, ou sur sa propre ligne sous une grande pochette |
| Progression | Barre et temps, l'un des deux, ou rien |
| Au changement de morceau | Les textes glissent, se fondent, ou rien |
| Masquer | En pause ou à l'arrêt, seulement à l'arrêt, ou jamais |
| Masquer après | Au bout de combien de secondes |
| Lecteurs | Les lecteurs affichés, voir plus bas |

« Texte seul » n'a pas de fond : il est posé sur votre scène avec une ombre douce.

## Choisir les lecteurs

Laissez **Lecteurs** vide pour afficher tout ce qui est joué. Sinon, écrivez des
noms séparés par des virgules. Une partie du nom suffit, avec ou sans majuscules.

- `Spotify` n'affiche que Spotify.
- `-Chrome` affiche tout sauf Chrome.
- `Spotify, VLC, -Chrome` affiche Spotify et VLC, jamais Chrome.

Un lecteur écarté est traité comme si rien n'était joué.

## Quand il manque quelque chose

- **Rien n'apparaît.** Vérifiez que le lecteur montre son morceau dans les commandes
  multimédias de votre système (sous Windows, à côté du volume). Sinon, OpenRecord
  ne sait pas ce qui est joué.
- **Pas de barre, ou pas de temps restant.** Le lecteur ne donne pas la durée du
  morceau. C'est le cas des radios en direct.
- **Une note violette à la place de la pochette.** Le lecteur ne donne pas de
  pochette.
- **Des carrés à la place des lettres.** Aucune police de votre système n'a ces
  caractères : installez-en une pour cette langue.
