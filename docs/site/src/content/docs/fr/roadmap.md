---
title: Feuille de route
description: Ce que Beholder sait faire aujourd'hui, ce qui est en cours et ce qui est prévu.
---

Beholder est construit par phases (voir `docs/SPEC.md`). Cette page est mise à jour à chaque étape terminée.

## Terminé

### Phase 1 : fondations
- Serveur Rust (axum + SQLite) et application de bureau (Tauri 2 + Leptos) pour Linux et Windows.
- Comptes avec nom d'utilisateur et mot de passe, sessions gardées dans le trousseau du système.
- Campagnes : création, invitation par code, nouveau code, image de couverture, titre.
- Règles de campagne : le MJ peut-il lire les notes privées des joueurs, et ce que les joueurs voient en combat.
- Synchronisation pensée pour les mauvaises connexions : modifications enregistrées sur votre ordinateur puis envoyées dès que possible, jamais appliquées deux fois ; fonctionnement hors ligne depuis le cache local ; pastille et bandeau de connexion.
- Interface en anglais et en français, modifiable à tout moment ; toute l'interface s'agrandit avec Ctrl + et Ctrl −.
- Image serveur, Docker Compose avec Caddy, installateurs construits par la CI.

### Phase 2 : notes et documents
- Notes en Markdown avec images.
- Publics : privé, MJ uniquement, tout le groupe, ou membres choisis. Le serveur n'envoie jamais une note hors de son public.
- **Révéler** au groupe en un clic ; un document révélé apparaît aussitôt chez tous.
- Édition à plusieurs pour les notes partagées, avec copies de conflit au lieu de texte perdu.

### Phase 3 : compendium
- **SRD 5.2** (règles 2024) : tous les sorts, monstres, objets, classes, sous-classes, espèces, historiques, dons, aptitudes, traits et états, consultables hors ligne.
- **Livres Open5e :** Kobold Press, Black Flag, Level Up A5E, SRD 5.1 et d'autres, 20 livres en tout.
- Le MJ choisit les sources de règles par campagne ; les joueurs ne téléchargent que celles-là.
- Même nom dans plusieurs sources : affiché une fois selon la priorité, les autres versions sous « Aussi dans ».
- Écran de crédits avec toutes les mentions de licence.
- **Bibliothèque du serveur :** les entrées propres à votre groupe (création maison et contenu des livres que vous possédez), partagées sur votre serveur, avec un éditeur par type d'entrée, l'import/export JSON et YAML et la priorité sur les autres sources. Le MJ peut masquer une entrée aux joueurs d'une campagne.
- **Import par collage :** coller une entrée ou un chapitre entier de sorts, monstres, objets magiques, dons ou sous-classes, relire les entrées détectées avec les doublons signalés, modifier n'importe laquelle et en accepter tout ou partie.
- **Gros imports :** des dizaines de milliers d'entrées par fichier, envoyées par lots, avec l'option de remplacer les entrées déjà présentes, l'annulation d'un import entier en une action (en conservant les entrées modifiées depuis), et les fichiers JSON de toute structure lus via des profils de correspondance enregistrés et exportables, avec un résumé avant l'import. Un convertisseur transforme les fichiers JSON de `dnd-data` en fichiers de bibliothèque, et le format des fichiers de bibliothèque est une norme documentée, avec un schéma JSON.
- **Import à l'installation :** avec `BEHOLDER_IMPORT_REPO`, le serveur importe une fois un dépôt organisé comme dnd-data, en un seul import annulable.

### Phase 4 : fiches de personnage
- Personnages avec une fiche assistée (modificateurs, sauvegardes, compétences, CA et emplacements de sorts calculés, multiclassage et magie de pacte compris), liens vers le compendium, modifications par le propriétaire et le MJ, et résumés pour le reste du groupe. Export et import en fichiers JSON.
- **Montée de niveau guidée :** choisissez la classe (ou une nouvelle pour multiclasser), voyez les aptitudes que les tables de classe et de sous-classe donnent à ce niveau, choisissez la sous-classe, +2 / +1 +1 ou un don aux niveaux d'amélioration de caractéristique, et une faveur épique au niveau 19, puis prenez la moyenne des points de vie, lancez-les ou entrez votre propre jet.

### Phase 5 : dés
- Jets faits par le serveur depuis la fiche (sauvegardes, compétences, tests, initiative, attaques, dégâts et soins à tout niveau d'emplacement, avantage, dégâts critiques) ou tapés à la main, journal partagé des 50 derniers jets, jets pour le MJ et jets secrets du MJ, et saisie de dés physiques.

### Phase 6 : suivi de combat et carte de combat
- Rencontres préparées à l'avance et jouées une à la fois, combattants issus du groupe, du compendium ou tapés à la main, initiative tapée ou lancée via le journal des dés, tours et rounds, dégâts et soins, états qui se décomptent, concentration, et santé des monstres exacte, vague ou masquée pour les joueurs. Une carte à grille carrée avec murs, zones et pions : le MJ contrôle tout et peut cacher n'importe quelle forme, les joueurs font glisser leur propre pion, et le MJ peut verrouiller la carte ou montrer les déplacements en direct. Terrains (difficile, eau, abri, visibilité), dangers avec des notes lisibles et des jets, portes et objets, et gabarits de zone (cercle, cône, ligne, cube) que les joueurs peuvent aussi poser pour leurs sorts. Un panneau permet au MJ de jouer n'importe quel monstre depuis son bloc de statistiques ou n'importe quel personnage depuis sa fiche, et le MJ peut voir la page de combat comme n'importe quel joueur. Sorts et attaques visent des cibles et ne lancent que le côté du lanceur, le MJ applique dégâts ou soins (entiers, moitié ou double) en un clic, les PV des personnages restent synchronisés avec leur fiche, et l'action, l'action bonus, la réaction et le déplacement de chaque combattant sont suivis, le déplacement étant compté à partir des pions.

### Phase 7 : cartes d'exploration
- Cartes dessinées pendant l'exploration, sur une grille sans bords, avec des couloirs qui prennent forme d'eux-mêmes, des salles de toute forme, des portes, des étages sans limite et des escaliers liés entre eux (à sens unique ou dans les deux sens). Chaque salle ou case de couloir a une note publique, une note du MJ et une note personnelle par joueur. Les cartes sont partagées avec le groupe ou gardées par le MJ, qui peut cacher des parties et les révéler plus tard. Des éléments comme des coffres et des pièges (les pièges cachés le restent), et des cartes de combat créées à partir d'une salle ou liées à elle. Un brouillard de guerre pour les cartes préparées par le MJ, révélées au pinceau. Chaque étage s'exporte en fichier SVG pour l'impression, avec ou sans les parties cachées pour le MJ.

### Phase 8 : systèmes de jeu : Bicorne (Empire)
- Une campagne se crée pour D&D 5e ou pour Bicorne, le système d'*Empire*. Une campagne Bicorne n'utilise que la bibliothèque du serveur, dont les sections de règles et les armes Bicorne (dégâts sur un résultat impair, pair ou un Triomphe, portée, rechargement) n'apparaissent que dans les campagnes de leur système ; le contenu est saisi par le groupe, jamais fourni avec l'application. Les personnages Bicorne ont leur propre fiche : les huit compétences, les attributs, les spécialisations, les traits (y compris négatifs), la Filouterie, une piste de blessures configurée case par case avec ses faces de dé, et une anomalie que seul le MJ voit jusqu'à ce qu'il la révèle. Les tests sont lancés par le serveur depuis la fiche ou pour n'importe quel PNJ : de 2 à 6 dés, doubles soustraits, dé de blessure pour les tests physiques, puis relances des traits, pivots des spécialisations, Filouterie dépensée depuis la fiche vers la réserve du MJ, relances forcées et dépenses de la réserve par le MJ, et Bérézinas assumées, chaque étape étant consignée. Combat : initiative 2d6 + Réflexes avec départage par la meilleure Observation, attaques contre la Défense ou les Réflexes avec une difficulté fixée par le serveur, dégâts des armes selon un résultat impair, pair ou un Triomphe, dégâts encaissés par des éraflures ou des blessures légères et graves choisies (sur la fiche pour les personnages joueurs), une éraflure pour tous à la fin de chaque tour, et des PNJ rapides avec leur propre piste de blessures. Voir [Jouer à Bicorne](/docs/fr/players/bicorne/).

### Phase 9 : création de personnage
- Un assistant semi-automatique pour D&D 5e (espèce, classe, historique, tableau standard, achat de points ou valeurs lancées avec les bonus de l'historique, compétences de classe, points de vie au niveau 1) et une fiche Bicorne guidée. Voir [Personnages](/docs/fr/players/characters/#création-guidée).

## En cours

Rien pour l'instant : la 1.0 est en préparation.

## Prévu

### Après la 1.0 : connexion Discord
- Se connecter avec Discord et le lier à un compte existant.

### Plus tard
- Carte de combat : images de fond, brouillard de guerre, mesure, images de pions.
- Application Android.
- Un bot Discord qui lance les dés avec les modificateurs de la fiche, synchronisé avec l'application.
- D'autres systèmes de jeu (par ex. Imperium Maledictum, L'Appel de Cthulhu) ; chaque source est déjà marquée de son système.
- Des systèmes de jeu maison définis dans l'application.
- Des scripts pour personnaliser le comportement d'une campagne.
- Un système de mods et d'extensions pour toute l'application.

## Limites connues

- Les liens des notes et du compendium ne sont pas encore cliquables.
- Les notes d'une campagne doivent tenir dans un message de synchronisation de 4 Mo (plusieurs centaines de notes habituelles).
- Les notes tapées hors ligne sont mises en file avec un enregistrement par pause de frappe.
- Les entrées du glossaire des règles (propriétés d'armes, bottes d'armes, compétences) ne sont pas encore dans le compendium.
- Les mentions OGL des livres Open5e sont générées à partir de leurs métadonnées, pas copiées des livres.
- Une mise à jour de l'application peut réinitialiser son cache local et perdre les modifications encore en attente hors ligne à ce moment.
- L'export de la bibliothèque enregistre dans le dossier Téléchargements ; il n'y a pas encore de fenêtre d'enregistrement.
- Les descriptions converties depuis `dnd-data` retrouvent leurs tables, titres et listes quand la présentation est reconnue ; le reste reste en texte aplati. Dans ces fichiers, les blocs de statistiques des monstres n'ont ni CA, ni points de vie, ni caractéristiques.
- Les fichiers `dnd-data` ne contiennent presque pas de règles de sous-classes : seules les 12 sous-classes des Free Basic Rules deviennent des entrées de sous-classe.
- Masquer une entrée ne fonctionne que pour la bibliothèque du serveur, pas pour le SRD ni les livres Open5e.
- Après la mise à jour du protocole 10, les jets stockés dans l'ancien format disparaissent une fois du journal des dés.
- Bicorne : le +1 pour chaque attaque déjà tentée contre la même cible dans un tour, et les actions spéciales (viser, feinter, désarmer…), s'appliquent en changeant le score ou les paliers à la main.
- La création guidée remplit la vitesse de l'espèce, les sauvegardes et compétences de la classe, et les compétences et le don de l'historique à partir d'un texte au format du SRD ; une espèce, une classe ou un historique qui existe aussi dans le SRD utilise la version du SRD, et les entrées présentes seulement dans d'autres sources peuvent laisser cela à la fiche.
- Les étages de carte exportés n'incluent pas les notes.

## Tailles

Mesurées sous Linux, compilations de production.

| Élément | Taille |
|---|---:|
| Interface (WASM, après `wasm-opt -Oz`) | 2,27 Mo (861 Ko compressé) |
| Application de bureau (binaire Linux, mesuré à la phase 3) | 6,1 Mo |
| Binaire du serveur | 10,2 Mo |
| Téléchargement du SRD 5.2 | 200 Ko |
| Les 20 livres Open5e | 1,6 Mo |
| RAM du serveur, au repos / en pointe (envoi d'une image de 40 MP) | 6 Mo / 157 Mo |
