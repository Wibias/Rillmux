import { Link } from "react-router";
import { useTranslation } from "react-i18next";
import { gameBoxArt, type GameViewerCount, type HelixGame } from "../lib/twitch/helix";
import "./GameGrid.css";

interface GameGridProps {
  games: HelixGame[];
  viewers?: Record<string, GameViewerCount>;
}

function ViewerCount({ value }: { value?: GameViewerCount }) {
  const { t } = useTranslation("routes");
  return (
    <span className="game-card__viewers" title={value?.partial ? t("gamesPartialHint") : undefined}>
      {value ? t(value.partial ? "gamesPartialViewers" : "gamesViewers", {
        viewers: value.count.toLocaleString(),
      }) : null}
    </span>
  );
}

export function GameGrid({ games, viewers }: GameGridProps) {
  return (
    <div className="game-grid">
      {games.map((game) => (
        <Link
          key={game.id}
          to={`/games/${game.id}`}
          className="game-card"
          title={game.name}
        >
          <span className="game-card__frame">
            <img
              src={gameBoxArt(game.box_art_url)}
              alt=""
              className="game-card__art"
              loading="lazy"
            />
          </span>
          <span className="game-card__name">{game.name}</span>
          {viewers ? <ViewerCount value={viewers[game.id]} /> : null}
        </Link>
      ))}
    </div>
  );
}
