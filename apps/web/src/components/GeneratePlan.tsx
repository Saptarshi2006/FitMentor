import { useEffect, useRef, useState } from "react";
import { Button } from "@/components/ui/button";
import { Sparkles } from "lucide-react";
import { toast } from "sonner";
import { triggerPlanGeneration } from "@/services/sync";

const POLL_MS = 5000;
const DEADLINE_MS = 90_000;

/**
 * Polls `onRefresh` until it reports data (`true`) or the deadline hits.
 * Shared by workouts / nutrition / tools empty states.
 */
function usePlanGeneration(onRefresh: () => Promise<boolean> | boolean) {
  const [generating, setGenerating] = useState(false);
  const [elapsed, setElapsed] = useState(0);
  const timers = useRef<{ poll?: ReturnType<typeof setInterval>; tick?: ReturnType<typeof setTimeout>; deadline?: ReturnType<typeof setTimeout> }>({});
  const refreshRef = useRef(onRefresh);
  refreshRef.current = onRefresh;

  const stop = () => {
    if (timers.current.poll) clearInterval(timers.current.poll);
    if (timers.current.tick) clearInterval(timers.current.tick);
    if (timers.current.deadline) clearTimeout(timers.current.deadline);
    timers.current = {};
    setGenerating(false);
  };

  useEffect(() => stop, []);

  const start = async () => {
    if (generating) return;
    setElapsed(0);
    setGenerating(true);
    try {
      const res = await triggerPlanGeneration();
      if (!res.ok) {
        stop();
        toast.error("Couldn't start plan generation — try again in a moment.");
        return;
      }
      toast.success("Generating your plan… this can take up to a minute.");
      const began = Date.now();
      const poll = async () => {
        let found = false;
        try {
          found = await Promise.resolve(refreshRef.current());
        } catch {
          found = false;
        }
        if (found) {
          stop();
          toast.success("Your plan is ready!");
        }
      };
      void poll();
      timers.current.poll = setInterval(poll, POLL_MS);
      timers.current.tick = setInterval(
        () => setElapsed(Math.round((Date.now() - began) / 1000)),
        1000,
      );
      timers.current.deadline = setTimeout(() => {
        stop();
        toast.info("Still generating — check back in a minute.");
      }, DEADLINE_MS);
    } catch {
      stop();
      toast.error("Something went wrong — try again.");
    }
  };

  return { generating, elapsed, start };
}

export function GeneratePlanCard({
  title,
  description,
  onRefresh,
}: {
  title: string;
  description: string;
  onRefresh: () => Promise<boolean> | boolean;
}) {
  const { generating, elapsed, start } = usePlanGeneration(onRefresh);

  return (
    <div className="rounded-2xl border border-white/10 bg-card/70 p-5 text-center backdrop-blur-xl">
      <div className="mx-auto mb-3 flex h-12 w-12 items-center justify-center rounded-xl bg-primary/15">
        <Sparkles className="h-6 w-6 text-primary" />
      </div>
      <p className="font-bold">{title}</p>
      <p className="mt-1 text-sm text-muted-foreground">{description}</p>
      <Button
        className="mt-4 h-11 w-full bg-gradient-hero font-semibold text-primary-foreground shadow-glow"
        onClick={() => void start()}
        disabled={generating}
      >
        {generating ? `Generating… ${elapsed}s` : "Generate my plan"}
      </Button>
    </div>
  );
}

export function GeneratePlanButton({
  onRefresh,
  label = "Generate a plan",
}: {
  onRefresh: () => Promise<boolean> | boolean;
  label?: string;
}) {
  const { generating, elapsed, start } = usePlanGeneration(onRefresh);

  return (
    <Button
      size="sm"
      variant="outline"
      className="mt-3 gap-2 border-primary/30 bg-primary/10 text-primary hover:bg-primary/20"
      onClick={() => void start()}
      disabled={generating}
    >
      <Sparkles className="h-3.5 w-3.5" />
      {generating ? `Generating… ${elapsed}s` : label}
    </Button>
  );
}
