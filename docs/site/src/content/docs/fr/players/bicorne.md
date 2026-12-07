---
title: Jouer à Bicorne (Empire)
description: "Menez une campagne sur le système Bicorne : contenu de la bibliothèque, fiches de personnage, tests avec la Filouterie, et combat avec les pistes de blessures."
sidebar:
  order: 11
---

Beholder peut mener des campagnes sur **Bicorne**, le système du jeu de rôle *Empire*, en plus de D&D 5e. Le système de jeu se choisit à la création de la campagne (**Système de jeu** dans la fenêtre de nouvelle campagne) et ne peut plus être changé ensuite.

Beholder ne fournit aucun contenu Bicorne. Les règles et les armes viennent de vos propres livres, saisies dans la bibliothèque du serveur par votre groupe.

## La bibliothèque

Une campagne Bicorne n'utilise que la bibliothèque du serveur : le SRD et les livres Open5e n'y sont pas disponibles, et le compendium n'affiche que les entrées du système de la campagne. Deux types d'entrée lui sont destinés :

- **Règle :** une section des règles, avec son système de jeu et un nom de section (Tests, Combat…).
- **Arme (Bicorne) :** les dégâts sur un résultat impair, un résultat pair et un Triomphe, la portée optimale, et les tours nécessaires pour recharger.
- **Spécialisation (Bicorne) :** une spécialisation et la compétence à laquelle elle appartient.
- **Trait (Bicorne) :** un trait, marqué négatif ou non.

La fiche de personnage et la création guidée proposent les spécialisations et les traits de la bibliothèque en un clic, et vous pouvez toujours saisir les vôtres.

Ajoutez-les dans l'éditeur de la bibliothèque, ou importez un [fichier de bibliothèque](/docs/fr/dev/library-format/) contenant des entrées `rule` et `bicorne-weapon`.

## La fiche de personnage

Un personnage créé dans une campagne Bicorne ouvre la fiche Bicorne :

- **Compétences et attributs :** les huit compétences (Combat, Discrétion, Érudition, Expression, Gaillardise, Observation, Rustique, Savoir-faire) et les trois attributs (Réflexes, Défense, Volonté), saisis comme sur votre fiche papier. Chacun a un bouton **Lancer**.
- **Spécialisations,** chacune liée à une compétence, et **traits,** qui peuvent être marqués négatifs.
- **Filouterie :** des boutons − et + et un maximum. Les points dépensés pendant les tests sont retirés d'ici automatiquement.
- **Blessures :** cliquez sur une case pour la cocher ou la décocher. **Configurer la piste** permet d'ajouter et de retirer des éraflures, des blessures légères et des blessures graves, et de donner une face de dé à une case, pour correspondre à votre fiche.
- **Anomalie :** seul le MJ la voit et l'écrit. Le joueur lit « reste à découvrir » jusqu'à ce que le MJ coche **Révélée au joueur**. Le serveur n'envoie jamais le texte au joueur avant.

## Les tests

Au-dessus des compétences, choisissez le nombre de dés (de 2 à 6), la difficulté (ou aucune), si le test est **physique**, et s'il n'est visible que du MJ. Cliquez ensuite sur **Lancer** à côté d'une compétence ou d'un attribut. Le serveur lance les dés, soustrait les doubles, garde un dé d'un triple et, pour un test physique, ajoute la plus haute face de blessure cochée comme un dé qui ne compte que pour les doubles.

La carte du test montre les dés, le total, la difficulté et le résultat en toutes lettres : **Bérézina** (sous 0), **Échec**, **Réussite** ou **Triomphe** (6 ou plus au-dessus de la difficulté). Cliquez sur un dé pour le modifier :

- **Relancer** grâce à un trait (une fois par trait et par test).
- **Pivoter** sur une face adjacente grâce à une spécialisation (une fois par spécialisation et par test). La face opposée n'est jamais proposée.
- Avec la Filouterie : **Relancer**, **Annuler** ou **Pivoter** le dé pour 1 point. **Tout relancer** coûte aussi 1 point.
- Après une Bérézina, **Assumer les conséquences** rapporte 1 point de Filouterie au personnage.

Le MJ peut aussi **forcer une relance** grâce à un trait négatif du personnage (le joueur gagne 1 point de Filouterie), et **changer un dé** en dépensant les points cédés par les joueurs, un point par face. La réserve est affichée sur la page des dés. Chaque modification est consignée sur la carte avec son auteur.

Le formulaire **Test sans personnage** du MJ, sur la page des dés, lance pour les PNJ avec n'importe quel score.

## Le combat

Le combat utilise le même suivi et la même carte de combat que D&D, avec ces différences :

- **Ajouter le groupe** copie le Combat, les Réflexes, la Défense et l'Observation de chaque personnage. **Ajout rapide** prend les caractéristiques d'un PNJ et son nombre d'éraflures, de blessures légères et de blessures graves.
- **L'initiative** lance 2d6 + Réflexes. En cas d'égalité, la meilleure Observation agit en premier.
- **Attaquer** depuis votre fiche, ou depuis la ligne d'un PNJ pour le MJ : choisissez la cible, si l'attaque vise la **Défense** (contact) ou les **Réflexes** (à distance, ou cible surprise), les paliers de +3 pour la portée, la couverture et la visibilité, et une arme de la bibliothèque ou des dégâts saisis. Le serveur fixe la difficulté d'après la cible, elle ne peut donc pas être choisie à la main. Quand la visibilité du combat est vague ou masquée, les joueurs ne voient ni les caractéristiques d'un PNJ ni la difficulté d'une attaque contre lui.
- **Dégâts :** une attaque réussie affiche les dégâts de l'arme sur la carte du test. Le MJ les applique en choisissant combien de blessures légères (3 points) et graves (6 points) la cible encaisse ; le reste va sur les éraflures, puis sur les cases libres suivantes. Les blessures d'un personnage vont sur sa fiche.
- **Fin du tour :** quand un nouveau tour commence, tous ceux encore debout subissent une éraflure.
- Un PNJ qui ne peut plus encaisser est hors de combat. Un personnage aussi, jusqu'à ce que son propriétaire ou le MJ clique sur **Remis sur pied** sur la fiche.

Le +1 pour chaque attaque déjà tentée contre la même cible ce tour, et les actions spéciales comme viser ou feinter, s'appliquent en changeant le score ou les paliers.
