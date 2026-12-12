using GunsOnly.Sim.Cobra;
using GunsOnly.Sim.Vehicles;

namespace GunsOnly.Sim.Tests.Cobra;

public class CobraFreeFlightTests
{
    static CobraMissionRuntime Create(bool freeFlight)
    {
        var definition = CobraCanyonDefinition.Create();
        return new CobraMissionRuntime(definition, definition.CreateTerrainSurface(),
            CobraCanyonRouteChoice.RiverGorge, windVelocityMps: CobraCanyonWindField.DefaultSynopticMps,
            freeFlight: freeFlight);
    }

    [Fact]
    public void AirStartIsTrimmedOnceAndLeavesThePilotInControl()
    {
        var sim = Create(false);
        double y0 = sim.Cobra.State.PositionWorldM.Y;
        Assert.InRange(sim.InitialCollective, 0.25, 0.35);
        for (int tick = 0; tick < 600; ++tick)
        {
            sim.Advance(new VerticalLiftPilotCommand(sim.InitialCollective, 0, 0, 0));
            Assert.InRange(sim.Cobra.State.PositionWorldM.Y - y0, -4.0, 4.0);
        }
        Assert.Equal(0, sim.AirframeSwaps);
        for (int tick = 0; tick < 120; ++tick)
            sim.Advance(new VerticalLiftPilotCommand(0, 0, 0, 0));
        Assert.True(sim.Cobra.Observation.VerticalSpeedMps < -1);
    }

    [Fact]
    public void PadStartCanLiftAndSettleWithoutTimePressureOrResets()
    {
        var sim = Create(true);
        var pad = CobraMissionRuntime.CreateCampEmberPadSpawn(sim.Definition, sim.Terrain);
        Assert.Equal(pad.PositionWorldM, sim.Cobra.State.PositionWorldM);
        Assert.Equal(0, sim.InitialCollective);
        Assert.Single(sim.AirframePool);
        Assert.Null(sim.LastPadDistanceM);
        double peak = 0;
        double trim = sim.Cobra.EstimateHoverCollective(sim.Cobra.State.GrossMassKg, 1.225);
        for (int tick = 0; tick < 1200; tick++)
        {
            double lever = tick < 360 ? Math.Min(tick / 300.0, trim) : tick < 720 ? 0.455 : 0.0;
            sim.Advance(new VerticalLiftPilotCommand(lever, 0, 0, 0));
            peak = Math.Max(peak, sim.Cobra.State.PositionWorldM.Y - pad.PositionWorldM.Y);
        }
        Assert.True(peak > 1.0);
        Assert.Equal(VehicleContactKind.StableSurfaceContact, sim.Cobra.Observation.Contact.Kind);
        Assert.True(sim.RecoveredAtFob);
        Assert.Equal(1, sim.Landings);
        Assert.NotNull(sim.LastPadDistanceM);
        Assert.Equal(sim.LastPadDistanceM, sim.BestPadDistanceM);
        Assert.True(sim.MissionFlyable);
        Assert.False(sim.GroundWarCombatLive);
        Assert.Equal(0, sim.AirframeSwaps);
    }
}
